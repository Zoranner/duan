# duan-cli

`duan-cli` is the installable command-line wrapper around the `duan`
library. The installed binary is named `duan`.

Commands are action-oriented:

```text
duan validate <scenario>
duan generate <scenario>
duan build <scenario>
duan run <scenario>
duan inspect <package>
duan deliver <scenario> --runner-binary <path> --out <dir>
```

`generate` writes a runner project under
`<scenario-dir>/.duan/build/runner` by default. `build` and `run` require
that runner to exist; they do not regenerate it implicitly. `run` starts
the generated runner through Cargo and reports the execution result.
