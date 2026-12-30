# Homebrew's formula for the released kbx.app, with its login service. Each release sets `url` and `sha256`
# (`mise run release:formula`).
class Kbx < Formula
  desc "Panel with every keyboard shortcut on the Mac, their clashes and the free keys"
  homepage "https://github.com/roalcantara/kbx"
  url "https://github.com/roalcantara/kbx/releases/download/v0.6.1/kbx-0.6.1-macos-arm64.zip"
  sha256 "b96b42a46d2dfe9acca995f065c3052ad018e38699bc08963923f14ec1a1453b"
  license "MIT"

  depends_on arch: :arm64
  depends_on macos: :ventura

  def install
    # The zip holds only kbx.app, and Homebrew enters an archive's only folder.
    (prefix/"kbx.app").install "Contents"
    bin.install_symlink prefix/"kbx.app/Contents/MacOS/kbx"
  end

  service do
    run [opt_prefix/"kbx.app/Contents/MacOS/kbx", "--background"]
    # Again after a crash, but not after ⌘Q.
    keep_alive successful_exit: false
    process_type :interactive
    # neovim's plugins and the other sources' commands may need Homebrew's.
    environment_variables PATH: std_service_path_env
    log_path var/"log/kbx.log"
    error_log_path var/"log/kbx.log"
  end

  def caveats
    <<~EOS
      kbx reads macOS's and most apps' shortcuts through Keyclash:
        brew install --cask hitpoint-hi/tap/keyclash
      Press Option-K to show the panel, or run `kbx`.
    EOS
  end

  test do
    assert_match "usage: kbx", shell_output("#{bin}/kbx --help 2>&1", 1)
  end
end
