/** What a command wants printed, and the code to exit with. */
export type Outcome = { stdout?: string; stderr?: string; exitCode: number };

export type Command = {
  /** One line for the list that `sonometer --help` prints. */
  summary: string;
  /** What `--help` after the command says below the summary. */
  help?: string;
  run: (args: string[]) => Outcome;
};
