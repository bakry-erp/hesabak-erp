import { chromium } from "playwright-core";

const endpoint = "http://127.0.0.1:9222";
const deadline = Date.now() + 45_000;

async function waitForWebViewDebugging() {
  let lastError = "WebView2 debugging endpoint is not ready";
  while (Date.now() < deadline) {
    try {
      const response = await fetch(`${endpoint}/json/version`);
      if (response.ok) return;
      lastError = `HTTP ${response.status}`;
    } catch (error) {
      lastError = error instanceof Error ? error.message : String(error);
    }
    await new Promise((resolve) => setTimeout(resolve, 300));
  }
  throw new Error(`WebView2 remote debugging did not become available: ${lastError}`);
}

let browser;
try {
  await waitForWebViewDebugging();
  browser = await chromium.connectOverCDP(endpoint, { timeout: 30_000 });

  const pages = browser.contexts().flatMap((context) => context.pages());
  if (pages.length === 0) {
    throw new Error("No WebView2 page was exposed for the Hesabak desktop window.");
  }

  const page = pages.find((candidate) => candidate.url().includes("tauri.localhost")) ?? pages[0];
  await page.waitForFunction(
    () => document.querySelector("#root")?.childElementCount > 0,
    null,
    { timeout: 45_000 },
  );

  const origin = await page.evaluate(() => window.location.origin);
  if (origin !== "http://tauri.localhost" && origin !== "https://tauri.localhost") {
    throw new Error(`Expected the embedded Tauri app origin, received: ${origin}`);
  }

  await page.waitForFunction(
    () => {
      const selects = Array.from(document.querySelectorAll("select"));
      return selects.length >= 2
        && Array.from(selects[1].options).some((option) => option.value === "admin");
    },
    null,
    { timeout: 45_000 },
  );

  const userOptions = await page.locator("select").nth(1).locator("option").allTextContents();
  if (userOptions.length < 1) {
    throw new Error("The native SQLite login-user list was empty.");
  }

  const password = page.locator('input[autocomplete="current-password"]');
  await password.waitFor({ state: "visible", timeout: 10_000 });
  await password.fill("123456");
  await page.getByRole("button", { name: "تسجيل الدخول للنظام" }).click();

  await page.getByRole("heading", { name: "تأمين حساب المستخدم", exact: true })
    .waitFor({ state: "visible", timeout: 30_000 });

  console.log(`PASS: embedded origin ${origin}; SQLite users loaded; admin login completed through Tauri IPC.`);
} catch (error) {
  console.error("WINDOWS_TAURI_IPC_LOGIN_FAILED:", error instanceof Error ? error.stack : error);
  process.exitCode = 1;
} finally {
  if (browser) {
    await browser.close().catch(() => {});
  }
}
