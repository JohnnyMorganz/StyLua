import * as vscode from "vscode";
import * as semver from "semver";
import { spawn, exec } from "child_process";

/**
 * `--respect-ignores` was added in StyLua 0.19.0, and older versions refuse to run with it.
 * If the version could not be determined, we assume a recent one.
 */
export function supportsRespectIgnores(version?: string): boolean {
  const parsed = semver.coerce(version);
  return parsed === null || semver.gte(parsed, "0.19.0");
}

export function formatCode(
  outputChannel: vscode.LogOutputChannel,
  path: string,
  code: string,
  filePath?: string,
  cwd?: string,
  startPos?: number,
  endPos?: number,
  version?: string
): Promise<string> {
  return new Promise((resolve, reject) => {
    const args = [];

    if (supportsRespectIgnores(version)) {
      args.push("--respect-ignores");
    }

    if (filePath) {
      args.push("--stdin-filepath");
      args.push(filePath);
    }

    if (startPos) {
      args.push("--range-start");
      args.push(startPos.toString());
    }
    if (endPos) {
      args.push("--range-end");
      args.push(endPos.toString());
    }

    const configPath = vscode.workspace
      .getConfiguration("stylua")
      .get<string>("configPath");
    if (configPath && configPath.trim() !== "") {
      args.push("--config-path");
      args.push(configPath);
    }

    if (
      vscode.workspace.getConfiguration("stylua").get("searchParentDirectories")
    ) {
      args.push("--search-parent-directories");
    }
    if (vscode.workspace.getConfiguration("stylua").get("verify")) {
      args.push("--verify");
    }

    args.push("-");

    outputChannel.debug(`${path} ${args.join(" ")}`);

    const child = spawn(`${path}`, args, {
      cwd,
    });
    let output = "";
    child.stdout.on("data", (data) => {
      output += data.toString();
    });
    child.stdout.on("close", () => {
      resolve(output);
    });
    child.stderr.on("data", (data) => reject(data.toString()));
    child.on("error", (err) =>
      reject(`Failed to start StyLua: ${err.message}`)
    );
    child.stdin.on("error", () => {
      // Suppress EPIPE when the process failed to spawn and stdin is already closed
    });

    child.stdin.write(code);
    child.stdin.end();
  });
}

export function executeStylua(
  path: string,
  args?: string[],
  cwd?: string
): Promise<string> {
  return new Promise((resolve, reject) => {
    const child = exec(
      `"${path}" ${args?.join(" ") ?? ""}`,
      {
        cwd,
      },
      (err, stdout) => {
        if (err) {
          reject(err);
          return;
        }
        resolve(stdout);
      }
    );
  });
}
