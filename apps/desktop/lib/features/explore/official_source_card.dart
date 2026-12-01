import 'package:material_ui/material_ui.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:go_router/go_router.dart';

import '../../app/theme/design_tokens.dart';
import '../../core/providers/official_versions_provider.dart';
import '../../core/providers/repository_providers.dart';

/// P5-09 (ADR 0009): a live, read-only view of Flutter versions from the
/// provider's own HTTPS metadata. Installing starts a real Rust job — the
/// version, URL and checksum are resolved again at install time, and PATH
/// changes stay behind the existing consent step.
class OfficialSourceCard extends ConsumerWidget {
  const OfficialSourceCard({super.key});

  Future<void> _install(
    BuildContext context,
    WidgetRef ref,
    String version,
  ) async {
    try {
      await ref
          .read(jobsRepositoryProvider)
          .startInstall(
            packageId: 'devkit.framework.flutter',
            packageLabel: 'Flutter SDK',
            version: version,
          );
      if (!context.mounted) return;
      context.go('/downloads');
    } catch (error) {
      if (!context.mounted) return;
      ScaffoldMessenger.of(context).showSnackBar(
        SnackBar(content: Text('Could not start the Flutter install: $error')),
      );
    }
  }

  @override
  Widget build(BuildContext context, WidgetRef ref) {
    final theme = Theme.of(context);
    final versions = ref.watch(flutterOfficialVersionsProvider);

    return Card(
      margin: const EdgeInsets.fromLTRB(
        DesignTokens.space5,
        0,
        DesignTokens.space5,
        DesignTokens.space3,
      ),
      child: versions.when(
        loading: () => const ListTile(
          title: Text('Flutter SDK'),
          subtitle: Text('Reading official versions…'),
          trailing: SizedBox(
            width: 24,
            height: 24,
            child: CircularProgressIndicator(strokeWidth: 2),
          ),
        ),
        error: (error, _) => ListTile(
          title: const Text('Flutter SDK'),
          subtitle: Text('Official versions unavailable: $error'),
        ),
        data: (list) => ExpansionTile(
          leading: Icon(
            Icons.cloud_download_outlined,
            color: theme.colorScheme.primary,
          ),
          title: const Text('Flutter SDK'),
          subtitle: const Text('Versions from the official release manifest'),
          children: [
            for (final version in list.take(5))
              ListTile(
                dense: true,
                title: Text(version.version),
                subtitle: Text(
                  version.releaseDate == null
                      ? version.channel
                      : '${version.channel} · ${version.releaseDate}',
                ),
                trailing: version.availableOnPlatform
                    ? TextButton(
                        onPressed: () =>
                            _install(context, ref, version.version),
                        child: const Text('Install'),
                      )
                    : const Text('Unavailable'),
              ),
          ],
        ),
      ),
    );
  }
}
