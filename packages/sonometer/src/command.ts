/** What a command wants printed, and the code to exit with. */
export type Outcome = {
  stdout?: string;
  stderr?: string;
  exitCode: number;
  /** Called once both are printed, just before the process ends. */
  printed?: () => void;
};

export type Command = {
  /** One line for the list that `sonometer --help` prints. */
  summary: string;
  /** What `--help` after the command says below the summary. */
  help?: string;
  /**
   * `tell` prints a line on standard error at once. A command that has to wait
   * answers with a promise that doesn't reject.
   */
  run: (args: string[], tell: (line: string) => void) => Outcome | Promise<Outcome>;
};
