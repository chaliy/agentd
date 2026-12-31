#!/usr/bin/env ruby
# Update only the release assets. The shared tap owns the formula and its tests.
version, checksums, tap = ARGV
unless ARGV.length == 3 && version.match?(/\A\d+\.\d+\.\d+\z/)
  abort "Usage: ruby scripts/update-homebrew.rb VERSION SHA256SUMS PATH_TO_HOMEBREW_TAP"
end

sums = {}
File.foreach(checksums) do |line|
  digest, filename, extra = line.split
  abort "Invalid checksum line" unless filename && !extra && digest.match?(/\A[0-9a-f]{64}\z/)
  abort "Duplicate checksum for #{filename}" if sums.key?(filename)

  sums[filename] = digest
end

path = File.join(tap, "Formula", "agentd.rb")
source = File.read(path)
release = "https://github.com/everruns/agentd/releases/download"
assets = %w[darwin-arm64 linux-arm64 linux-amd64].map { |platform| "agentd-#{platform}.tar.gz" }
# A changed layout or incomplete release must leave the original file intact.
updated = source.gsub(%r{url "#{Regexp.escape(release)}/v[\d.]+/([^/"]+)"(\s+)sha256 "[a-f0-9]{64}"}) do
  filename = Regexp.last_match(1)
  spacing = Regexp.last_match(2)
  abort "Unexpected or duplicate archive: #{filename}" unless assets.delete(filename)
  abort "Missing checksum for #{filename}" unless sums.key?(filename)

  %(url "#{release}/v#{version}/#{filename}"#{spacing}sha256 "#{sums.fetch(filename)}")
end
abort "Missing formula entries: #{assets.join(', ')}" unless assets.empty?
File.write(path, updated) unless source == updated
