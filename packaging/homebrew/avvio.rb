class Avvio < Formula
  desc "Cross-platform bootable USB creator for Linux and macOS"
  homepage "https://github.com/ParkWardRR/avvio-boot-creator"
  url "https://github.com/ParkWardRR/avvio-boot-creator/archive/refs/tags/v0.0.1.tar.gz"
  sha256 "PLACEHOLDER"
  license "BlueOak-1.0.0"
  head "https://github.com/ParkWardRR/avvio-boot-creator.git", branch: "main"

  depends_on "rust" => :build
  depends_on "node" => :build

  def install
    cd "crates/avvio-cli/web" do
      system "npm", "ci"
      system "npm", "run", "build"
    end

    system "cargo", "install", *std_cargo_args(path: "crates/avvio-cli")
  end

  test do
    assert_match "avvio", shell_output("#{bin}/avvio --version")
    assert_match "info", shell_output("#{bin}/avvio --help")
  end
end
