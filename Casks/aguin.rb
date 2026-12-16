cask "aguin" do
  version "0.1.3"
  sha256 "cffa641a39218fa60c363c04e4d376bbcbadb3fd079b156662a39b50c9ba49fa"

  url "https://github.com/paour/aguin/releases/download/v#{version}/Aguin-#{version}-macos-universal.zip"
  name "Aguin"
  desc "Viewer for the atuin shell history and coding-agent threads"
  homepage "https://github.com/paour/aguin"

  depends_on :macos

  app "Aguin.app"
  binary "#{appdir}/Aguin.app/Contents/MacOS/aguin"

  # The app has only an ad-hoc signature, so Gatekeeper blocks it while it is quarantined.
  postflight_steps do
    run "/usr/bin/xattr",
        args:           ["-dr", "com.apple.quarantine", "{{appdir}}/Aguin.app"],
        writable_paths: ["{{appdir}}/Aguin.app"]
  end

  zap trash: "~/Library/Application Support/aguin"
end
