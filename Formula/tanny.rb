# Install with:
#   brew tap soasme/tanny https://github.com/soasme/tanny
#   brew install tanny
class Tanny < Formula
  desc "Model-check Python's Temporal Typing specifications with Manyan"
  homepage "https://tanny.julin.ai"
  url "https://github.com/soasme/tanny.git", tag: "v0.12.0"
  license "MIT"
  head "https://github.com/soasme/tanny.git", branch: "main"

  depends_on "rust" => :build

  def install
    system "cargo", "install", *std_cargo_args(path: "crates/tanny")
  end

  test do
    (testpath/"clock.py").write <<~PYTHON
      from dataclasses import dataclass
      from typing import Annotated

      from temporal_typing import Action, Invariant, Model, State, spec


      @spec(type_ok=Invariant(lambda s: s.hr in range(1, 13)))
      @dataclass
      class HourClock:
          hr: State[int] = 1

          def tick(self) -> Annotated[None, Action()]:
              self.hr = self.hr + 1 if self.hr != 12 else 1


      model = Model(HourClock)
    PYTHON
    assert_match "PASS", shell_output("#{bin}/tanny check clock.py")
  end
end
