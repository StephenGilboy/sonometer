# The core is asked twice

**Chosen.** `sonometer check` calls the core two times. First it passes the parsed files of `.sonometer/`, and the core returns the paths that the definitions name. TypeScript then reads those files, and calls the core again with everything: the parsed definitions, the parsed case files and validation sets, and which paths exist. The second call returns the whole answer.

**Why.** The core may not read files, and TypeScript may hold no rule. Finding the paths inside a definition needs knowledge of its fields, so the core does it.

**Turned down.** TypeScript picking the paths out itself, because the fields would then be written in two languages. Passing the core a function that reads files, because the boundary is data.

**Would change it.** A definition that names a file which names another file.
