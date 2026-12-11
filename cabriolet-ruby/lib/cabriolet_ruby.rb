# frozen_string_literal: true

require_relative "cabriolet_ruby/version"

# The compiled extension defines Cabriolet::Native (parse, search, and
# the Cabinet class). The Ruby cabriolet gem probes
# `defined?(Cabriolet::Native)` to route through the Rust engine and
# falls back to its pure-Ruby reader when this gem is absent or the
# extension was skipped (non-CRuby engines).
# The cross-built gems stage one binary per Ruby ABI
# (lib/<gem>/<major>.<minor>/<ext>.so); source installs compile a
# single binary directly under lib/<gem>/.
begin
  abi = RUBY_VERSION.split(".")[0, 2].join(".")
  require "cabriolet_ruby/#{abi}/cabriolet_ruby"
rescue LoadError
  require "cabriolet_ruby/cabriolet_ruby"
end
