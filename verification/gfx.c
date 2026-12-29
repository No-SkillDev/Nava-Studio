/* Synthetic window, no screen capture. Build with Zig and the pinned Vulkan SDK headers. */
#define COBJMACROS
#define WIN32_LEAN_AND_MEAN
#include <windows.h>
#include <stdio.h>
#include <stdlib.h>
#include <math.h>
#define W 1920
#define H 1080
static HWND window;
static int x, y;
static float bg[]={.06f,.11f,.19f,1}, ball[]={.85f,.97f,.28f,1},bat[]={.15f,.76f,.99f,1};
#ifndef USE_VULKAN
#include <initguid.h>
#include <d3d11_1.h>
static ID3D11Device *dev;
static ID3D11DeviceContext *ctx;
static ID3D11DeviceContext1 *im;
static IDXGISwapChain *chain;
static ID3D11RenderTargetView *target;
#define CHECK(f) do{ HRESULT hr=(f);if(FAILED(hr)){fprintf(stderr,"%d %lx\n",__LINE__,hr);exit(3);} }while(0)
static void init(void) {
 DXGI_SWAP_CHAIN_DESC info={0};
 info.BufferDesc.Width=W; info.BufferDesc.Height=H;
 info.BufferDesc.Format=DXGI_FORMAT_R8G8B8A8_UNORM;
 info.SampleDesc.Count=1; info.BufferUsage=DXGI_USAGE_RENDER_TARGET_OUTPUT;
 info.BufferCount=2;info.OutputWindow=window;info.Windowed=TRUE;info.SwapEffect=DXGI_SWAP_EFFECT_FLIP_DISCARD;
 CHECK(D3D11CreateDeviceAndSwapChain(NULL,D3D_DRIVER_TYPE_HARDWARE,NULL,0,NULL,0,D3D11_SDK_VERSION,&info,&chain,&dev,NULL,&ctx));
 CHECK(ID3D11DeviceContext_QueryInterface(ctx,&IID_ID3D11DeviceContext1,(void**)&im));
 ID3D11Texture2D *texture=NULL;
 CHECK(IDXGISwapChain_GetBuffer(chain,0,&IID_ID3D11Texture2D,(void**)&texture));
 CHECK(ID3D11Device_CreateRenderTargetView(dev,(ID3D11Resource*)texture,NULL,&target));
 ID3D11Texture2D_Release(texture);
}
static void draw(void) {
 D3D11_RECT a={x,y,x+62,y+62}, b={30,y*8/10,54,y*8/10+170};
 ID3D11DeviceContext_ClearRenderTargetView(ctx,target,bg);
 ID3D11DeviceContext1_ClearView(im,(ID3D11View*)target,ball,&a,1);
 ID3D11DeviceContext1_ClearView(im,(ID3D11View*)target,bat,&b,1);
 CHECK(IDXGISwapChain_Present(chain,0,0));
}
static void done(void){
 ID3D11RenderTargetView_Release(target);ID3D11DeviceContext1_Release(im);
 IDXGISwapChain_Release(chain);ID3D11DeviceContext_Release(ctx);ID3D11Device_Release(dev);
}
#else
#define VK_USE_PLATFORM_WIN32_KHR
#include <vulkan/vulkan.h>
#define CHECK(f) do{VkResult status=(f);if(status!=VK_SUCCESS&&status!=VK_SUBOPTIMAL_KHR){fprintf(stderr,"%d %d\n",__LINE__,status);exit(4);}}while(0)
static VkInstance instance;
static VkSurfaceKHR surface;
static VkPhysicalDevice gpu;
static VkDevice dev;
static VkQueue queue;
static VkSwapchainKHR chain;
static VkRenderPass pass;
static VkImageView views[16];
static VkFramebuffer targets[16];
static VkCommandPool pool;
static VkCommandBuffer cmd;
static VkSemaphore available,complete;
static uint32_t count;
static void init(void){
 const char *names[]={"VK_KHR_surface","VK_KHR_win32_surface"};
 VkApplicationInfo app={.sType=VK_STRUCTURE_TYPE_APPLICATION_INFO,.pApplicationName="Nava Rally",.apiVersion=VK_API_VERSION_1_0};
 VkInstanceCreateInfo ci={.sType=VK_STRUCTURE_TYPE_INSTANCE_CREATE_INFO,.pApplicationInfo=&app,.enabledExtensionCount=2,.ppEnabledExtensionNames=names};
 CHECK(vkCreateInstance(&ci,NULL,&instance));
 VkWin32SurfaceCreateInfoKHR si={.sType=VK_STRUCTURE_TYPE_WIN32_SURFACE_CREATE_INFO_KHR,.hinstance=GetModuleHandleW(NULL),.hwnd=window};
 CHECK(vkCreateWin32SurfaceKHR(instance,&si,NULL,&surface));
 uint32_t n=1;
 CHECK(vkEnumeratePhysicalDevices(instance,&n,&gpu));
 VkQueueFamilyProperties families[32]; n=32;
 vkGetPhysicalDeviceQueueFamilyProperties(gpu,&n,families);
 uint32_t family=0; for(;family<n;family++){
  VkBool32 present; CHECK(vkGetPhysicalDeviceSurfaceSupportKHR(gpu,family,surface,&present));
  if(present&&(families[family].queueFlags&VK_QUEUE_GRAPHICS_BIT))break;
 }
 if(family==n)exit(5);
 const float priority=1.0f;
 VkDeviceQueueCreateInfo qi={.sType=VK_STRUCTURE_TYPE_DEVICE_QUEUE_CREATE_INFO,.queueFamilyIndex=family,.queueCount=1,.pQueuePriorities=&priority};
 const char *swap="VK_KHR_swapchain";
 VkDeviceCreateInfo device={.sType=VK_STRUCTURE_TYPE_DEVICE_CREATE_INFO,.queueCreateInfoCount=1,.pQueueCreateInfos=&qi,.enabledExtensionCount=1,.ppEnabledExtensionNames=&swap};
 CHECK(vkCreateDevice(gpu,&device,NULL,&dev));vkGetDeviceQueue(dev,family,0,&queue);
 VkSurfaceCapabilitiesKHR caps;
 CHECK(vkGetPhysicalDeviceSurfaceCapabilitiesKHR(gpu,surface,&caps));
 n=64; VkSurfaceFormatKHR fmts[64];CHECK(vkGetPhysicalDeviceSurfaceFormatsKHR(gpu,surface,&n,fmts));
 if(!n)exit(6);
 VkSurfaceFormatKHR fmt=fmts[0]; for(uint32_t i=0;i<n;++i)if(fmts[i].format==VK_FORMAT_B8G8R8A8_UNORM)fmt=fmts[i];
 VkSwapchainCreateInfoKHR sc={.sType=VK_STRUCTURE_TYPE_SWAPCHAIN_CREATE_INFO_KHR,.surface=surface,.minImageCount=caps.minImageCount,
 .imageFormat=fmt.format,.imageColorSpace=fmt.colorSpace,.imageExtent={W,H},.imageArrayLayers=1,.imageUsage=VK_IMAGE_USAGE_COLOR_ATTACHMENT_BIT|VK_IMAGE_USAGE_TRANSFER_SRC_BIT,
 .imageSharingMode=VK_SHARING_MODE_EXCLUSIVE,.preTransform=caps.currentTransform,.compositeAlpha=VK_COMPOSITE_ALPHA_OPAQUE_BIT_KHR,.presentMode=VK_PRESENT_MODE_FIFO_KHR,.clipped=VK_TRUE};
 CHECK(vkCreateSwapchainKHR(dev,&sc,NULL,&chain));
 VkAttachmentDescription attachment={.format=fmt.format,.samples=VK_SAMPLE_COUNT_1_BIT,.loadOp=VK_ATTACHMENT_LOAD_OP_CLEAR,.storeOp=VK_ATTACHMENT_STORE_OP_STORE,
 .initialLayout=VK_IMAGE_LAYOUT_UNDEFINED,.finalLayout=VK_IMAGE_LAYOUT_PRESENT_SRC_KHR};
 VkAttachmentReference ref={0,VK_IMAGE_LAYOUT_COLOR_ATTACHMENT_OPTIMAL};
 VkSubpassDescription sub={.pipelineBindPoint=VK_PIPELINE_BIND_POINT_GRAPHICS,.colorAttachmentCount=1,.pColorAttachments=&ref};
 VkRenderPassCreateInfo rp={.sType=VK_STRUCTURE_TYPE_RENDER_PASS_CREATE_INFO,.attachmentCount=1,.pAttachments=&attachment,.subpassCount=1,.pSubpasses=&sub};
 CHECK(vkCreateRenderPass(dev,&rp,NULL,&pass));
 VkImage images[16];count=16; CHECK(vkGetSwapchainImagesKHR(dev,chain,&count,images));
 for(uint32_t i=0;i<count;++i){
  VkImageViewCreateInfo vc={.sType=VK_STRUCTURE_TYPE_IMAGE_VIEW_CREATE_INFO,.image=images[i],.viewType=VK_IMAGE_VIEW_TYPE_2D,.format=fmt.format,.subresourceRange={VK_IMAGE_ASPECT_COLOR_BIT,0,1,0,1}};
  CHECK(vkCreateImageView(dev,&vc,NULL,&views[i]));
  VkFramebufferCreateInfo fc={.sType=VK_STRUCTURE_TYPE_FRAMEBUFFER_CREATE_INFO,.renderPass=pass,.attachmentCount=1,.pAttachments=&views[i],.width=W,.height=H,.layers=1};
  CHECK(vkCreateFramebuffer(dev,&fc,NULL,&targets[i]));
 }
 VkCommandPoolCreateInfo pc={.sType=VK_STRUCTURE_TYPE_COMMAND_POOL_CREATE_INFO,.flags=VK_COMMAND_POOL_CREATE_RESET_COMMAND_BUFFER_BIT,.queueFamilyIndex=family};
 CHECK(vkCreateCommandPool(dev,&pc,NULL,&pool));
 VkCommandBufferAllocateInfo ac={.sType=VK_STRUCTURE_TYPE_COMMAND_BUFFER_ALLOCATE_INFO,.commandPool=pool,.commandBufferCount=1};
 CHECK(vkAllocateCommandBuffers(dev,&ac,&cmd));
 VkSemaphoreCreateInfo sm={.sType=VK_STRUCTURE_TYPE_SEMAPHORE_CREATE_INFO};
 CHECK(vkCreateSemaphore(dev,&sm,NULL,&available)); CHECK(vkCreateSemaphore(dev,&sm,NULL,&complete));
}
static void draw(void){
 uint32_t index;CHECK(vkAcquireNextImageKHR(dev,chain,2000000000,available,VK_NULL_HANDLE,&index));
 VkCommandBufferBeginInfo begin={.sType=VK_STRUCTURE_TYPE_COMMAND_BUFFER_BEGIN_INFO}; CHECK(vkBeginCommandBuffer(cmd,&begin));
 VkClearValue color; memcpy(&color,bg,16);
 VkRenderPassBeginInfo render={.sType=VK_STRUCTURE_TYPE_RENDER_PASS_BEGIN_INFO,.renderPass=pass,.framebuffer=targets[index],.renderArea={{0,0},{W,H}},.clearValueCount=1,.pClearValues=&color};
 vkCmdBeginRenderPass(cmd,&render,VK_SUBPASS_CONTENTS_INLINE);
 VkClearAttachment ca={.aspectMask=VK_IMAGE_ASPECT_COLOR_BIT};
 VkClearRect a={{{x,y},{62,62}},0,1}, b={{{30,y*8/10},{24,170}},0,1};
 memcpy(&ca.clearValue,ball,16);vkCmdClearAttachments(cmd,1,&ca,1,&a);
 memcpy(&ca.clearValue,bat,16);vkCmdClearAttachments(cmd,1,&ca,1,&b);
 vkCmdEndRenderPass(cmd); CHECK(vkEndCommandBuffer(cmd));
 VkPipelineStageFlags stage=VK_PIPELINE_STAGE_COLOR_ATTACHMENT_OUTPUT_BIT;
 VkSubmitInfo submit={.sType=VK_STRUCTURE_TYPE_SUBMIT_INFO,.waitSemaphoreCount=1,.pWaitSemaphores=&available,.pWaitDstStageMask=&stage,.commandBufferCount=1,.pCommandBuffers=&cmd,.signalSemaphoreCount=1,.pSignalSemaphores=&complete};
 CHECK(vkQueueSubmit(queue,1,&submit,VK_NULL_HANDLE));
 VkPresentInfoKHR present={.sType=VK_STRUCTURE_TYPE_PRESENT_INFO_KHR,.waitSemaphoreCount=1,.pWaitSemaphores=&complete,.swapchainCount=1,.pSwapchains=&chain,.pImageIndices=&index};
 CHECK(vkQueuePresentKHR(queue,&present)); CHECK(vkQueueWaitIdle(queue));
}
static void done(void){
 vkDeviceWaitIdle(dev); vkDestroySemaphore(dev,available,NULL);vkDestroySemaphore(dev,complete,NULL);vkDestroyCommandPool(dev,pool,NULL);
 for(uint32_t i=0;i<count;i++){vkDestroyFramebuffer(dev,targets[i],NULL);vkDestroyImageView(dev,views[i],NULL);}
 vkDestroyRenderPass(dev,pass,NULL);vkDestroySwapchainKHR(dev,chain,NULL);vkDestroyDevice(dev,NULL);vkDestroySurfaceKHR(instance,surface,NULL);vkDestroyInstance(instance,NULL);
}
#endif
int WINAPI WinMain(HINSTANCE hi,HINSTANCE prev,LPSTR args,int show) {
 SetProcessDPIAware();
 WNDCLASSW cls={.lpfnWndProc=DefWindowProcW,.hInstance=hi,.lpszClassName=L"NavaRallyTest"};
 if(!RegisterClassW(&cls))return 1;
 window=CreateWindowExW(WS_EX_NOACTIVATE,cls.lpszClassName,L"Nava Rally Test",WS_POPUP,0,0,W,H,NULL,NULL,hi,NULL);
 if(!window)return 2;
 SetWindowPos(window,HWND_BOTTOM,0,0,W,H,SWP_NOACTIVATE|SWP_SHOWWINDOW);
 init();ULONGLONG start=GetTickCount64();
 while(IsWindow(window)&&GetTickCount64()-start<70000) {
  MSG msg;
  while(PeekMessageW(&msg,NULL,0,0,PM_REMOVE))DispatchMessageW(&msg);
  double t=(GetTickCount64()-start)*.001;
  x=(int)(930+820*sin(t*2.9));y=(int)(505+443*cos(t*3.1));
  draw();Sleep(11);
 }
 done();return 0;
}
