// How Chromium is started to play the browser game. On Linux the CI has no graphics card: WebGPU, Vulkan
// and the page itself must all be drawn by SwiftShader. With only WebGPU there, the page and the game could
// not share a picture, and Chromium destroyed the device a few hundredths of a second after the start.
export const WITH_GPU = [
  '--enable-unsafe-webgpu',
  ...(process.platform === 'linux'
    ? ['--enable-features=Vulkan', '--use-webgpu-adapter=swiftshader', '--use-vulkan=swiftshader', '--use-angle=swiftshader']
    : []),
];
