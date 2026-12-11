# frozen_string_literal: true

require_relative "lib/cabriolet_ruby/version"

Gem::Specification.new do |spec|
  spec.name = "cabriolet_ruby"
  spec.version = CabrioletRuby::VERSION
  spec.platform = Gem::Platform::RUBY

  spec.authors = ["Ribose Inc."]
  spec.email = ["open.source@ribose.com"]

  spec.summary = "Native Rust extension for the cabriolet gem."
  spec.description = "Magnus/rb-sys extension exposing the Rust cabriolet CAB reader " \
                     "(none/MSZIP/LZX/Quantum, embedded-cabinet search, multi-cabinet sets) " \
                     "to Ruby as Cabriolet::Native. The Ruby cabriolet gem uses it when " \
                     "available and falls back to its pure-Ruby reader otherwise."
  spec.homepage = "https://github.com/omnizip/cabriolet-rs"
  spec.license = "MIT OR Apache-2.0"

  spec.metadata = {
    "bug_tracker_uri" => "https://github.com/omnizip/cabriolet-rs/issues",
    "homepage_uri" => "https://github.com/omnizip/cabriolet-rs",
    "source_code_uri" => "https://github.com/omnizip/cabriolet-rs",
    "rubygems_mfa_required" => "true",
  }

  # Rust extension
  spec.extensions = ["ext/cabriolet_ruby/extconf.rb"]

  spec.files = Dir.glob("{lib,ext}/**/*") + %w[
    cabriolet_ruby.gemspec
  ]
  spec.files.reject! { |f| File.directory?(f) }
  # Cargo build trees are never gem content.
  spec.files.reject! { |f| f.include?("/target/") || f.start_with?("target/") }
  # Compiled artifacts are never tracked and the ruby (source) gem
  # stays source-only: rake-compiler puts the compiled extension into
  # platform gems, and a host .bundle must never leak into it.
  spec.files.reject! { |f| f =~ %r{\.(dll|so|dylib|lib|bundle)\Z} }
  # The engine crate (ext/cabriolet) is synced in at build time and is
  # REQUIRED gem content: the extension builds it from the installed
  # tree. It stays out of git via .gitignore, not out of the gem.
  spec.require_paths = ["lib"]

  spec.required_ruby_version = ">= 3.2.0"
end
