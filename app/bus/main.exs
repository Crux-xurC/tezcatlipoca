# the bus: started by bin/tzp-bus; compiled beforehand in the Nix package (ebin), here otherwise
unless Code.ensure_loaded?(TzpBus) do
  {:ok, _, _} = Kernel.ParallelCompiler.compile(Path.wildcard(Path.join(__DIR__, "lib/*.ex")))
end

TzpBus.main()
