import 'dart:async';

import 'package:material_ui/material_ui.dart';

import '../../data/offline/downloads.dart';
import '../../ui/wp_symbol.dart';
import '../download_controls.dart';
import '../i18n/language.dart';
import '../saved_settings.dart';
import '../server/live_tile.dart';
import '../server/settings_list.dart';
import '../settings/heading.dart';

class SavedLine extends StatefulWidget {
  const SavedLine(this.downloads, {super.key});
  final Downloads downloads;

  @override
  State<SavedLine> createState() => _SavedLineState();
}

class _SavedLineState extends State<SavedLine> {
  int? _bytes;

  @override
  void initState() {
    super.initState();
    unawaited(_measure());
  }

  Future<void> _measure() async {
    final saved = await widget.downloads.stored();
    if (!mounted) return;
    setState(() => _bytes = saved.fold<int>(0, (sum, one) => sum + one.bytes));
  }

  Future<void> _open() async {
    await openPreference<void>(context, SavedSettings(widget.downloads));
    if (mounted) await _measure();
  }

  @override
  Widget build(BuildContext context) => SettingsLine(
    context.words.settingsSavedBooks,
    detail: switch (_bytes) {
      final all? when all > 0 => context.words.wideSavedSize(sizeLabel(all)),
      0 => context.words.wideSavedNone,
      _ => null,
    },
    leading: const PlainTile(WpSymbol.download, Color(0xff28b856)),
    open: () => unawaited(_open()),
  );
}
