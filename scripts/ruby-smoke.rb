#!/usr/bin/env ruby
# frozen_string_literal: true

# Smoke test for the cabriolet-ruby magnus extension. Run after
# copying the built cdylib next to this script as
# cabriolet_ruby.<DLEXT> (bundle on macOS, so on Linux):
#
#   ruby scripts/ruby-smoke.rb fixtures/simple_none.cab

require "fileutils"
require "rbconfig"
ext = RbConfig::CONFIG["DLEXT"]
dir = __dir__
unless File.exist?(File.join(dir, "cabriolet_ruby.#{ext}"))
  built = Dir.glob(File.join(dir, "..", "target", "debug", "libcabriolet_ruby.{dylib,so}")).first
  raise "extension not built" unless built

  FileUtils.cp(built, File.join(dir, "cabriolet_ruby.#{ext}"))
end
$LOAD_PATH.unshift(dir)
require "cabriolet_ruby"


data = File.binread(ARGV.fetch(0))
cab = Cabriolet.parse(data)
files = cab.files
raise "no files listed" if files.empty?

raise "folders empty" if cab.folders.empty?

content = cab.extract(0)
raise "extract(0) empty" if content.nil? || content.empty?

named = cab.extract_by_name(files[0]["name"])
raise "extract_by_name mismatch" unless named == content

junk = "MSCF" + ("\0" * 32)
raise "false signature parsed" unless Cabriolet.search(junk).empty?

raise "detect wrong" unless Cabriolet.detect(data) == "cab"

merged = Cabriolet.parse(data).append(cab)
raise "append lost files" unless merged.files.length == files.length * 2

puts "ruby smoke: #{files.length} files listed, extract ok, search/detect/append ok"
