const fs = require("node:fs");
const path = require("node:path");
const { execFileSync } = require("node:child_process");

const root = path.resolve(__dirname, "..");

// Cargo 的 target 目录可能被全局 config.toml 改到别处，这里以 cargo metadata 为准
const metadata = JSON.parse(
  execFileSync("cargo", ["metadata", "--no-deps", "--format-version", "1"], {
    cwd: root,
    encoding: "utf8",
  }),
);
const releaseDir = path.join(metadata.target_directory, "release");
const distDir = path.join(root, "dist", "xn-monitor");
const distRoot = path.join(root, "dist");
const zipPath = path.join(distRoot, "xn-monitor-portable.zip");

fs.rmSync(distRoot, { recursive: true, force: true });
fs.mkdirSync(distDir, { recursive: true });

for (const file of [
  "xn-monitor.exe",
  "ohm_bridge.dll",
  "LibreHardwareMonitorLib.dll",
]) {
  const source = file === "xn-monitor.exe"
    ? path.join(releaseDir, file)
    : path.join(root, file);

  if (!fs.existsSync(source)) {
    throw new Error(`缺少打包文件: ${source}`);
  }

  fs.copyFileSync(source, path.join(distDir, file));
}

execFileSync("powershell.exe", [
  "-NoProfile",
  "-ExecutionPolicy", "Bypass",
  "-Command",
  `Compress-Archive -LiteralPath '${distDir}' -DestinationPath '${zipPath}' -Force`,
], { cwd: root, stdio: "inherit" });

console.log(`绿色版目录: ${distDir}`);
console.log(`绿色版压缩包: ${zipPath}`);
