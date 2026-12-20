const { chromium } = require('playwright')
const { pathToFileURL } = require('node:url')
const assert = require('node:assert/strict')

async function test() {
  const browser = await chromium.launch({ channel: 'chrome', args: ['--enable-unsafe-swiftshader'] })
  try {
    const page = await browser.newPage({ viewport: { width: 390, height: 844 } })
    page.setDefaultTimeout(9000)
    const errors = []
    page.on('pageerror', e => { errors.push(e.message); console.error(e) })
    await page.addInitScript(() => {
      window.AudioContext = class extends AudioContext {
        constructor(options) {
          super(options)
          window.meter = this.createAnalyser()
        }
      }
      const connect = AudioNode.prototype.connect
      AudioNode.prototype.connect = function (target, ...args) {
        if (target === this.context.destination) connect.call(this, window.meter)
        return connect.call(this, target, ...args)
      }
    })
    await page.goto(pathToFileURL(require('node:path').resolve(__dirname, '../index.html')).href)
    await page.locator('.drawing').click()
    await page.click('[data-loop]')
    await page.keyboard.down('1')
    await page.waitForFunction(() => {
      const wave = new Float32Array(meter.fftSize)
      meter.getFloatTimeDomainData(wave)
      return wave.some(sample => Math.abs(sample) > 0.001)
    })
    await page.keyboard.up('1')
    await page.click('[data-note="4"]')
    await page.click('[data-loop]')
    await page.click('[data-save]')
    await page.fill('.sy-name input', 'Loop test')
    await page.click('.sy-name button')
    await page.emulateMedia({ reducedMotion: 'reduce' })
    await page.reload()
    await page.click('[data-tracks]')
    await page.getByText('Loop test').click()
    await page.waitForSelector('[data-loop][data-state="play"]')
    assert.deepEqual(errors, [])
    console.log('Passed intro skip, audio output, keyboard and pad input, loop save and reload')
  } finally {
    await browser.close()
  }
}
test().catch(error => { console.error(error); process.exitCode = 1 })
