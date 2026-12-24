import { vi } from "vitest";
import type { GitGateway } from "../../domain/repositories/GitGateway";
import type { PullRequestGateway } from "../../domain/repositories/PullRequestGateway";
import type { IssueGateway } from "../../domain/repositories/IssueGateway";
import type { GitHubIssue } from "../../domain/features/issue";
import type {
  GitCommit,
  GitFileEntry,
  GitMergeResult,
  GitStatus,
} from "../../domain/workspace/git";
import type {
  GhStatus,
  PullRequestCheck,
  PullRequestInfo,
} from "../../domain/workspace/pullRequest";

/** Estado git razonable para tests; se sobrescribe lo que necesite cada caso. */
export function makeGitStatus(overrides: Partial<GitStatus> = {}): GitStatus {
  return {
    branch: "feat/git-y-pr",
    upstream: "origin/feat/git-y-pr",
    ahead: 0,
    behind: 0,
    remote: "git@github.com:acme/app.git",
    mainBranch: "main",
    files: [],
    ...overrides,
  };
}

export function makeGitFile(overrides: Partial<GitFileEntry> = {}): GitFileEntry {
  return {
    path: "src/a.ts",
    oldPath: null,
    status: "modified",
    index: "M",
    worktree: null,
    staged: true,
    additions: 2,
    deletions: 1,
    binary: false,
    ...overrides,
  };
}

/**
 * Gateway git fake y en memoria: el stage modifica el estado que devuelve y el
 * commit elimina lo preparado. Permite inyectar errores de hook o de push.
 */
export function makeGitGateway(
  options: {
    status?: GitStatus;
    stagedDiff?: string;
    commits?: GitCommit[];
    stageError?: unknown;
    commitError?: unknown;
    pushError?: unknown;
    diffError?: unknown;
    mergeResult?: GitMergeResult;
    mergeError?: unknown;
  } = {},
) {
  let current = options.status ?? makeGitStatus();
  const apply = (paths: string[], staged: boolean) => {
    current = {
      ...current,
      files: current.files.map((file) =>
        paths.includes(file.path)
          ? {
              ...file,
              staged,
              index: staged ? (file.index ?? "M") : null,
              status: staged && file.status === "untracked" ? "added" : file.status,
            }
          : file,
      ),
    };
    return current;
  };

  const status = vi.fn(async () => current);
  const stage = vi.fn(async (_projectPath: string, paths: string[]) => {
    if (options.stageError) throw options.stageError;
    return apply(paths, true);
  });
  const unstage = vi.fn(async (_projectPath: string, paths: string[]) => {
    if (options.stageError) throw options.stageError;
    return apply(paths, false);
  });
  const stagedDiff = vi.fn(async () => {
    if (options.diffError) throw options.diffError;
    return options.stagedDiff ?? "diff --git a/src/a.ts b/src/a.ts\n+linea\n";
  });
  const commit = vi.fn(async (_projectPath: string, _message: string) => {
    if (options.commitError) throw options.commitError;
    current = {
      ...current,
      files: current.files.filter((file) => !file.staged),
      ahead: current.ahead + 1,
    };
    return { oid: "abc1234567890" };
  });
  const push = vi.fn(
    async (
      _projectPath: string,
      input: { branch: string; setUpstream: boolean; remote?: string },
    ) => {
      if (options.pushError) throw options.pushError;
      const upstream = input.setUpstream
        ? `${input.remote ?? "origin"}/${input.branch}`
        : (current.upstream ?? `${input.remote ?? "origin"}/${input.branch}`);
      current = { ...current, upstream, ahead: 0, behind: 0 };
      return {
        branch: input.branch,
        remote: input.remote ?? "origin",
        upstream,
      };
    },
  );
  const commits = vi.fn(async () => options.commits ?? []);
  const mergeWorktree = vi.fn(async () => {
    if (options.mergeError) throw options.mergeError;
    return (
      options.mergeResult ?? {
        status: "merged" as const,
        files: 1,
        additions: 1,
        deletions: 0,
        conflicts: [],
        message: null,
      }
    );
  });

  const gateway: GitGateway = {
    status,
    stage,
    unstage,
    stagedDiff,
    commit,
    push,
    commits,
    mergeWorktree,
  };
  return {
    gateway,
    status,
    stage,
    unstage,
    stagedDiff,
    commit,
    push,
    commits,
    mergeWorktree,
    get current() {
      return current;
    },
    setStatus(next: GitStatus) {
      current = next;
    },
  };
}

/** Gateway de pull requests fake con estado de gh, PR y checks configurables. */
export function makePullRequestGateway(
  options: {
    ghStatus?: GhStatus;
    pr?: PullRequestInfo | null;
    checks?: PullRequestCheck[];
    viewError?: unknown;
    checksError?: unknown;
    createError?: unknown;
    createdUrl?: string;
  } = {},
) {
  const ghStatus: GhStatus = options.ghStatus ?? {
    installed: true,
    authenticated: true,
    version: "gh version 2.60.0",
    message: null,
    docsUrl: "https://cli.github.com/manual/gh_auth_login",
  };
  const status = vi.fn(async () => ghStatus);
  const view = vi.fn(async () => {
    if (options.viewError) throw options.viewError;
    return options.pr ?? null;
  });
  const checks = vi.fn(async () => {
    if (options.checksError) throw options.checksError;
    return options.checks ?? [];
  });
  const create = vi.fn(
    async (
      _projectPath: string,
      _input: { base: string; head: string; title: string; body: string },
    ) => {
      if (options.createError) throw options.createError;
      return { url: options.createdUrl ?? "https://github.com/acme/app/pull/12" };
    },
  );
  const gateway: PullRequestGateway = { status, view, checks, create };
  return { gateway, status, view, checks, create };
}

/** Gateway de issues fake: estado de gh y listas por búsqueda configurables. */
export function makeIssueGateway(
  options: {
    ghStatus?: GhStatus;
    issues?: GitHubIssue[];
    listError?: unknown;
  } = {},
) {
  const ghStatus: GhStatus = options.ghStatus ?? {
    installed: true,
    authenticated: true,
    version: "gh version 2.60.0",
    message: null,
    docsUrl: "https://cli.github.com/manual/gh_auth_login",
  };
  const status = vi.fn(async () => ghStatus);
  const list = vi.fn(
    async (_projectPath: string, _options?: { search?: string; limit?: number }) => {
      if (options.listError) throw options.listError;
      return options.issues ?? [];
    },
  );
  const gateway: IssueGateway = { status, list };
  return { gateway, status, list };
}
