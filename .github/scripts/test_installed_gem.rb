#!/usr/bin/env ruby
# frozen_string_literal: true

# Runs AFTER `gem install` of a built cabriolet_ruby gem (never from
# the source directory): the extension must load and the CAB reader
# must work end to end on this platform.

require "cabriolet_ruby"

raise "Cabriolet::Native missing — extension did not load" unless defined?(Cabriolet::Native)

# Minimal single-file stored CAB, assembled against the Ruby byte
# layouts (36-byte header, 8-byte CFDATA without a reserved byte) so
# the smoke has no fixture dependency.
body = "third"
name = "c.txt"

cfdata = [0].pack("V") + [body.bytesize].pack("v") + [body.bytesize].pack("v") + body
folder_data_start = 36 + 8 + 16 + name.bytesize + 1
folder = [folder_data_start].pack("V") + [1].pack("v") + [0].pack("v")
file_record = [body.bytesize].pack("V") + [0].pack("V") + [0].pack("v") +
              [0].pack("v") + [0].pack("v") + [0x20].pack("v") + name + "\0"
total = folder_data_start + cfdata.bytesize
header = "MSCF" + "\0" * 4 + [total].pack("V") + "\0" * 4 +
         [36].pack("V") + "\0" * 4 + [1, 3].pack("C*") + [1].pack("v") +
         [1].pack("v") + [0].pack("v") + [0x1234].pack("v") + [0].pack("v")
raise "header must be 36 bytes" unless header.bytesize == 36

cab_bytes = header + folder + file_record + cfdata

cab = Cabriolet::Native.parse(cab_bytes)
files = cab.files
raise "expected 1 file, got #{files.length}" unless files.length == 1
raise "wrong name: #{files[0]["name"]}" unless files[0]["name"] == name

content = cab.extract(0)
raise "wrong content" unless content == body

raise "detect wrong" unless Cabriolet::Native.detect(cab_bytes) == "cab"

puts "cabriolet_ruby installed-gem smoke: parse/extract/detect ok (#{files.length} file)"
