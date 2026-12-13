/* xn-monitor launcher — Node.js 入口
 * 用法:
 *   node start.js          // 运行模式：启动器常驻，Ctrl+C 或关闭窗口时一起退出
 *   node start.js dev      // 开发热重载模式
 *   npm start              // 同 node start.js
 *   npm start dev          // 同 node start.js dev
 */

const { spawn, spawnSync } = require("node:child_process");
const path = require("node:path");

const root = __dirname;
const mode = (process.argv[2] || "run").toLowerCase();

const scripts = {
    run: "scripts\\launch.ps1",
    dev: "scripts\\dev.ps1",
};

if (!scripts[mode]) {
    console.error(`[xn-monitor] 未知模式: ${mode}`);
    console.error("  用法: node start.js [run|dev]");
    process.exit(1);
}

// 调用 PowerShell 执行对应脚本
const ps1 = path.join(root, scripts[mode]);
const args = [
    "-NoProfile",
    "-ExecutionPolicy", "Bypass",
    "-File", ps1,
];

// 优先使用 PowerShell 7（pwsh），其模块更完整；缺失时回退到 Windows PowerShell
function resolveShell() {
    for (const candidate of ["pwsh.exe", "pwsh", "powershell.exe"]) {
        const probe = spawnSync(candidate, ["-NoProfile", "-Command", "exit 0"], {
            stdio: "ignore",
            timeout: 5000,
        });
        if (probe.status === 0) {
            return candidate;
        }
    }
    return "powershell.exe";
}

const shell = resolveShell();

console.log(`[xn-monitor] 以 "${mode}" 模式启动 → ${ps1} (${shell})`);

const child = spawn(shell, args, {
    cwd: root,
    stdio: "inherit",
});

let stopping = false;

function killChildTree() {
    if (!child.pid || child.exitCode !== null || child.signalCode !== null) {
        return;
    }
    try {
        spawnSync("taskkill", ["/PID", String(child.pid), "/T", "/F"], { stdio: "ignore" });
    } catch (err) {
        console.error("[xn-monitor] 结束子进程失败:", err.message);
    }
}

function handleStop() {
    if (stopping) {
        return;
    }
    stopping = true;
    // 先让 PowerShell 走 Ctrl+C 清理；超时再强杀整棵进程树
    setTimeout(killChildTree, 5000).unref();
}

process.on("SIGINT", handleStop);
process.on("SIGBREAK", handleStop);
process.on("SIGHUP", handleStop);
process.on("SIGTERM", handleStop);
process.on("exit", killChildTree);

child.on("exit", (code) => {
    if (code !== 0 && code !== null) {
        console.error(`[xn-monitor] 退出码: ${code}`);
    }
    process.exit(code ?? 0);
});

child.on("error", (err) => {
    console.error("[xn-monitor] 启动失败:", err.message);
    process.exit(1);
});
