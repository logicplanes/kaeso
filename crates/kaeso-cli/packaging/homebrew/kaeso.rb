class Kaeso < Formula
  desc "One command for every Kaeso instance you use"
  homepage "https://kaeso.app"
  version "{{version}}"
  license "MIT"

  on_macos do
    on_arm do
      url "{{url aarch64-apple-darwin}}"
      sha256 "{{sha256 aarch64-apple-darwin}}"
    end
    on_intel do
      url "{{url x86_64-apple-darwin}}"
      sha256 "{{sha256 x86_64-apple-darwin}}"
    end
  end

  on_linux do
    on_arm do
      url "{{url aarch64-unknown-linux-musl}}"
      sha256 "{{sha256 aarch64-unknown-linux-musl}}"
    end
    on_intel do
      url "{{url x86_64-unknown-linux-musl}}"
      sha256 "{{sha256 x86_64-unknown-linux-musl}}"
    end
  end

  def install
    bin.install "kaeso"
    man1.install Dir["man/*.1"]
    bash_completion.install "completions/kaeso.bash" => "kaeso"
    zsh_completion.install "completions/_kaeso"
    fish_completion.install "completions/kaeso.fish"
  end

  test do
    assert_match version.to_s, shell_output("#{bin}/kaeso --version")
  end
end
