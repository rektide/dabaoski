import assert from "node:assert/strict"
import type { Journey } from "../frames.ts"

const journey: Journey = async test => {
  const { frames: [frame], page, motion, touch, textScale, checkStill } = test
  const stage = frame.locator(".stage")
  const status = frame.getByRole("status")
  const button = (name: string) => frame.getByRole("button", { name, exact: true })
  const radio = (name: string) => frame.getByRole("radio", { name, exact: true })
  const caption = async (expected: string) => {
    await status.locator("span").filter({ hasText: expected }).waitFor()
    assert.equal((await status.textContent())?.trim(), expected)
  }
  const beat = async (name: string) => {
    await frame.locator(`.stage[data-beat="${name}"]`).waitFor()
    return checkStill(frame)
  }
  const heights = [await beat("ready")]
  const pin = frame.locator(".pin")
  const fold = frame.locator(".fold")
  const originalPin = await pin.elementHandle()
  const originalStatus = await status.elementHandle()
  const pinRect = () => pin.evaluate(node => {
    const { x, y, width, height } = node.getBoundingClientRect()
    const { scrollX, scrollY } = node.ownerDocument.defaultView!
    return { x: x + scrollX, y: y + scrollY, width, height }
  })
  const rect = await pinRect()
  const samePin = async () => {
    assert.ok(await pin.evaluate((node, original) => node === original, originalPin))
    assert.deepEqual(await pinRect(), rect)
  }
  const activate = async (name: string) => {
    if (touch) await button(name).tap()
    else await button(name).click()
  }
  const focus = async (name: string) => assert.ok(await button(name).evaluate(node => node.matches(":focus")), name)
  const first = button("Look at the card")
  const replay = button("Replay")
  assert.ok(await button("Previous").isDisabled())
  assert.ok(!await radio("Circle").isChecked() && !await radio("Square").isChecked())
  assert.equal(await frame.locator("post-scene").evaluate(node => node.shadowRoot!.activeElement), null)
  assert.equal(await frame.getByRole("img").count(), 0)

  // First trip without a prediction, then two independent choices after replay.
  for (const guess of [undefined, "Circle", "Square"]) {
    if (guess) {
      const captionSpan = await status.locator("span").elementHandle()
      if (touch) await radio(guess).tap()
      else {
        await radio("Circle").focus()
        if (guess === "Square") await page.keyboard.press("ArrowRight")
        else await page.keyboard.press("Space")
      }
      assert.ok(await radio(guess).isChecked())
      assert.ok(await status.locator("span").evaluate((node, original) => node === original, captionSpan),
        "native radio is the sole announcement for a prediction")
      await captionSpan.dispose()
    }
    if (touch) await activate("Look at the card")
    else {
      await first.focus()
      await page.keyboard.press("Enter")
    }
    heights.push(await beat("open"))
    assert.equal(await stage.getAttribute("data-from"), "ready")
    if (!touch) await focus("Keep looking")
    await caption("The fold is shut. The pin is still in place.")
    for (let repeat = 0; repeat < 2; repeat++) {
      const oldSpan = await status.locator("span").elementHandle()
      await activate("Keep looking")
      await caption("The fold stays shut.")
      assert.equal(await stage.getAttribute("data-from"), "ready")
      assert.ok(await status.locator("span").evaluate((node, original) => node !== original, oldSpan))
      assert.ok(await status.evaluate((node, original) => node === original, originalStatus))
      if (!touch) await focus("Keep looking")
      await samePin()
      await oldSpan.dispose()
    }

    assert.equal(await fold.evaluate(node => getComputedStyle(node).transitionDuration),
      motion === "reduce" ? "0s" : "0.26s")
    if (motion !== "reduce") {
      await fold.evaluate(node => {
        node.removeAttribute("data-moving")
        node.addEventListener("transitionrun", () => node.setAttribute("data-moving", ""), { once: true })
      })
    }
    await activate("Lift the fold")
    heights.push(await beat("shown"))
    await caption(`Inside the fold: a square.${guess ? ` Your guess was ${guess}.` : ""}`)
    if (!touch) await focus("Set the fold down")
    await samePin()
    if (motion === "reduce") {
      assert.equal(await fold.evaluate(node => node.getAnimations().length), 0)
      assert.equal(await fold.evaluate(node => getComputedStyle(node).transform), "matrix(1, 0, 0, 0.18, 0, 0)")
      await activate("Set the fold down")
    } else {
      // Reverse as soon as the transform starts, while it is still in flight.
      await frame.locator(".fold[data-moving]").waitFor({ state: "attached" })
      await button("Set the fold down").evaluate(node => (node as HTMLButtonElement).click())
    }
    await beat("open")
    await caption("The fold is down. The pin stayed put.")
    assert.equal(await stage.getAttribute("data-from"), "shown")
    await samePin()
    await fold.evaluate(async node => {
      await Promise.allSettled(node.getAnimations().map(animation => animation.finished))
    })
    assert.equal(await fold.evaluate(node => getComputedStyle(node).transform), "none")

    await activate("Previous")
    await beat("ready")
    await caption("The folded card is on the table. The bronze pin marks the upper corner.")
    if (!touch) await focus("Look at the card")
    assert.equal(await radio("Circle").isChecked(), guess === "Circle")
    assert.equal(await radio("Square").isChecked(), guess === "Square")

    // First leave ready again: Replay must clear both the beat and the guess.
    await activate("Look at the card")
    await beat("open")
    await activate("Replay")
    await beat("ready")
    assert.equal(await stage.getAttribute("data-from"), null)
    assert.ok(!await radio("Circle").isChecked() && !await radio("Square").isChecked())
    if (!touch) await focus("Replay")
  }

  if (!touch) {
    // With focus on Replay, Tab must leave the frame for the next host control.
    await page.locator("main").evaluate(main => {
      const after = main.ownerDocument.createElement("button")
      after.textContent = "After the picture"
      main.append(after)
    })
    await replay.focus()
    await page.keyboard.press("Tab")
    assert.ok(await page.getByRole("button", { name: "After the picture" }).evaluate(node => node.matches(":focus")))
  }
  if (textScale === 2) {
    const frameHeight = await frame.locator("html").evaluate(node => node.clientHeight)
    assert.ok(Math.max(...heights) > frameHeight, "fixture exercises a scrollable tall still")
  }
  console.log(`Card ${test.width}px / ${motion} / ${textScale}x: tallest still ${Math.max(...heights)}px`)
}

export default journey
