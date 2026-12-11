# frozen_string_literal: true

require_relative "cabriolet_ruby/version"

# The compiled extension defines Cabriolet::Native (parse, search, and
# the Cabinet class). The Ruby cabriolet gem probes
# `defined?(Cabriolet::Native)` to route through the Rust engine and
# falls back to its pure-Ruby reader when this gem is absent or the
# extension was skipped (non-CRuby engines).
require "cabriolet_ruby/cabriolet_ruby"
