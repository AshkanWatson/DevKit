/// Live version listing for official-provider packages (P5-09, ADR 0009).
///
/// The versions are read from the provider's own HTTPS metadata through Rust
/// (`list_provider_versions`); nothing is hard-coded and no catalog row is
/// hand-edited. Under `flutter test` a committed fixture stands in for the
/// real metadata so widget tests never touch the network.
library;

import 'dart:io' show Platform;

import 'package:flutter_riverpod/flutter_riverpod.dart';

import '../bridge/api/sources.dart' as bridge_sources;
import '../bridge/api/sources.dart' show ProviderVersionDto;

bool get _runningInFlutterTest =>
    Platform.environment.containsKey('FLUTTER_TEST');

final flutterOfficialVersionsProvider =
    FutureProvider<List<ProviderVersionDto>>((ref) async {
      if (_runningInFlutterTest) {
        // Committed fixture values from the verified 3.50.1 official manifest.
        return const [
          ProviderVersionDto(
            version: '3.50.1',
            channel: 'stable',
            releaseDate: '2026-11-20',
            availableOnPlatform: true,
          ),
          ProviderVersionDto(
            version: '3.50.0',
            channel: 'stable',
            releaseDate: '2026-11-11',
            availableOnPlatform: true,
          ),
          ProviderVersionDto(
            version: '3.47.8',
            channel: 'stable',
            releaseDate: '2026-10-23',
            availableOnPlatform: true,
          ),
        ];
      }
      return bridge_sources.listProviderVersions(
        packageId: 'devkit.framework.flutter',
      );
    });
