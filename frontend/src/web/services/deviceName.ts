export function createDeviceName(userAgent: string): string {
  const platform = /android/i.test(userAgent) ? 'android'
    : /iphone|ipad|ipod/i.test(userAgent) ? 'ios'
    : /windows/i.test(userAgent) ? 'windows'
    : /macintosh|mac os x/i.test(userAgent) ? 'mac'
    : /linux/i.test(userAgent) ? 'linux'
    : 'device'

  // Edge、Opera 等 UA 也包含 Chrome，iOS 浏览器则都包含 Safari，先匹配具体浏览器。
  const browser = /edg(e|a|ios)?\//i.test(userAgent) ? 'edge'
    : /opr\/|opera/i.test(userAgent) ? 'opera'
    : /firefox\/|fxios\//i.test(userAgent) ? 'firefox'
    : /chrome\/|crios\//i.test(userAgent) ? 'chrome'
    : /safari\//i.test(userAgent) ? 'safari'
    : 'browser'

  return `${platform}-${browser}-${Math.floor(1000 + Math.random() * 9000)}`
}
