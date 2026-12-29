/* Nava Engine 3, GPL-2.0-or-later. All pixel access stays on the video thread. */
#include "obs.h"
#include "util/platform.h"
#include "util/threading.h"
#include <string.h>

enum { WIDTH = 64, HEIGHT = 36, ROW = WIDTH * 4 };
extern bool nava_observe(uint8_t *,const uint8_t *,uint32_t);
extern uint64_t nava_probe_due(uint64_t,bool,uint8_t,bool);

struct nava_probe {
    obs_source_t *source;
    gs_texrender_t *target;
    gs_stagesurf_t *staging;
    uint64_t submitted, next;
    volatile long snapshot;
    uint16_t samples, changes;
    uint8_t previous[HEIGHT * ROW];
    bool pending, seen, canvas, candidate;
    uint8_t moving;
};

static void read_previous(struct nava_probe *p)
{
    uint8_t *data = NULL;
    uint32_t pitch = 0;
    if (!gs_stagesurface_map(p->staging, &data, &pitch))
        return;
    if (data && pitch >= ROW) {
        const bool changed = nava_observe(p->previous, data, pitch);
        if (p->seen && changed) {
            p->changes++;
            if (p->moving < 4) p->moving++;
        } else {
            p->moving = 0;
        }
        p->seen = true;
        p->samples++;
        os_atomic_store_long(&p->snapshot, (long)(((uint32_t)p->samples << 16) | p->changes));
    }
    gs_stagesurface_unmap(p->staging);
}

static void probe_draw(void *arg)
{
    struct nava_probe *p = arg;
    const uint64_t now = os_gettime_ns();
    if (now < p->next)
        return;

    /* Read the preceding sample, never the texture submitted on this tick. */
    if (p->pending) {
        read_previous(p);
        p->pending = false;
        p->next = nava_probe_due(p->submitted, false, p->moving, p->candidate);
        if (now < p->next)
            return;
    }
    p->submitted = now;
    p->next = nava_probe_due(now, false, p->moving, p->candidate);
    gs_texture_t *texture = p->canvas ? obs_get_main_texture() : NULL;
    const uint32_t w = texture ? gs_texture_get_width(texture) : obs_source_get_width(p->source);
    const uint32_t h = texture ? gs_texture_get_height(texture) : obs_source_get_height(p->source);
    if (!w || !h)
        return;
    gs_texrender_reset(p->target);
    if (!gs_texrender_begin(p->target, WIDTH, HEIGHT))
        return;
    struct vec4 clear = {0};
    gs_clear(GS_CLEAR_COLOR, &clear, 1.0f, 0);
    gs_ortho(0.0f, (float)w, 0.0f, (float)h, -100.0f, 100.0f);
    gs_blend_state_push();
    if (texture)
        obs_render_main_texture();
    else
        obs_source_video_render(p->source);
    gs_blend_state_pop();
    gs_texrender_end(p->target);
    gs_stage_texture(p->staging, gs_texrender_get_texture(p->target));
    p->pending = true;
    p->next = nava_probe_due(now, true, p->moving, p->candidate);
}

static void release_probe(struct nava_probe *p)
{
    obs_enter_graphics();
    if (p->target) gs_texrender_destroy(p->target);
    if (p->staging) gs_stagesurface_destroy(p->staging);
    obs_leave_graphics();
    obs_source_release(p->source);
    bfree(p);
}

void *nava_probe_open(obs_source_t *source, bool canvas)
{
    if (!source || !(source = obs_source_get_ref(source)))
        return NULL;
    struct nava_probe *p = bzalloc(sizeof(*p));
    p->source = source;
    p->candidate = strcmp(obs_source_get_unversioned_id(source), "window_capture")==0;
    p->canvas = canvas && !p->candidate;
    obs_enter_graphics();
    p->target = gs_texrender_create(GS_BGRA, GS_ZS_NONE);
    p->staging = gs_stagesurface_create(WIDTH, HEIGHT, GS_BGRA);
    obs_leave_graphics();
    if (!p->target || !p->staging) {
        release_probe(p);
        return NULL;
    }
    obs_add_main_rendered_callback(probe_draw, p);
    return p;
}

uint32_t nava_probe_read(void *arg)
{
    struct nava_probe *p = arg;
    return p ? (uint32_t)os_atomic_load_long(&p->snapshot) : 0;
}

void nava_probe_close(void *arg)
{
    struct nava_probe *p = arg;
    if (!p) return;
    /* Removal synchronizes with the draw callback via libobs' callback lock. */
    obs_remove_main_rendered_callback(probe_draw, p);
    release_probe(p);
}

struct nava_swap {
    obs_source_t *original, *replacement;
    obs_sceneitem_t *previous;
    struct vec2 size;
    bool switched;
};

static bool find_base(obs_scene_t *scene, obs_sceneitem_t *item, void *arg)
{
    (void)scene;
    struct nava_swap *swap = arg;
    if (obs_sceneitem_get_source(item) != swap->original)
        return true;
    swap->previous = item;
    return false;
}

static void swap_base(void *arg, obs_scene_t *scene)
{
    struct nava_swap *swap = arg;
    obs_scene_enum_items(scene, find_base, swap);
    if (!swap->previous)
        return;
    obs_sceneitem_t *item = obs_scene_add(scene, swap->replacement);
    if (!item)
        return;
    obs_sceneitem_set_bounds_type(item, OBS_BOUNDS_SCALE_INNER);
    obs_sceneitem_set_bounds(item, &swap->size);
    obs_sceneitem_set_order_position(item, 0);
    obs_sceneitem_remove(swap->previous);
    swap->switched = true;
}

/* The window provider can match by title alone. Do not promote it unless
 * both live providers report the same complete target at handover. */
bool nava_switch_game(obs_scene_t *scene, obs_source_t *game, obs_source_t *window, uint32_t cx, uint32_t cy)
{
    if (!scene || !game || !window || !cx || !cy ||
        strcmp(obs_source_get_unversioned_id(game), "game_capture") ||
        strcmp(obs_source_get_unversioned_id(window), "window_capture"))
        return false;
    calldata_t a = {0}, b = {0};
    obs_enter_graphics();
    bool ok = proc_handler_call(obs_source_get_proc_handler(game), "get_hooked", &a) &&
              proc_handler_call(obs_source_get_proc_handler(window), "get_hooked", &b) &&
              calldata_bool(&a,"hooked") && calldata_bool(&b,"hooked");
    const char *fields[] = {"title","class","executable"};
    for (size_t i = 0; ok && i < 3; i++) {
        const char *x = calldata_string(&a,fields[i]), *y = calldata_string(&b,fields[i]);
        ok = x && y && *x && strcmp(x,y)==0;
    }
    calldata_free(&a);
    calldata_free(&b);
    obs_leave_graphics();
    if (!ok) return false;
    struct nava_swap swap = {.original=game, .replacement=window};
    vec2_set(&swap.size, (float)cx, (float)cy);
    obs_scene_atomic_update(scene, swap_base, &swap);
    return swap.switched;
}
