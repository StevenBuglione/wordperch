import 'package:material_ui/material_ui.dart';

import '../../data/reader_account.dart';
import '../components.dart';
import '../i18n/language.dart';
import '../library_session.dart';
import 'pane.dart';
import 'phone_rows.dart';

class SeriesVisibility extends StatefulWidget {
  const SeriesVisibility(this.session, {super.key});
  final LibrarySession session;

  @override
  State<SeriesVisibility> createState() => _SeriesVisibilityState();
}

class _SeriesVisibilityState extends State<SeriesVisibility> {
  static const setting = 'library.missingVolumes';
  late final account = widget.session.account;
  late Future<Values> request = account.preferences();
  bool? saved;
  bool busy = false;

  Future<void> change(bool hide) async {
    if (busy) return;
    setState(() => busy = true);
    try {
      final result = await account.change(setting, hide ? 'hide' : 'show');
      if (!mounted) return;
      saved = result[setting] == 'hide';
      widget.session.refresh();
    } on Object catch (error) {
      if (mounted) toast(context, humanError(error));
    } finally {
      if (mounted) setState(() => busy = false);
    }
  }

  @override
  Widget build(BuildContext context) {
    final w = context.words;
    return Pending(
      request,
      (values) => PhoneGroup(
        [
          PhoneToggle(
            w.settingsHideMissingVolumes,
            saved ?? values[setting] == 'hide',
            busy ? null : change,
          ),
        ],
        title: SettingsPane.holds(context) ? null : w.settingsSeries,
        after: SettingsPane.holds(context) ? 20 : null,
        footer: w.clientHideGapsNote,
      ),
      retry: () => setState(() => request = account.preferences()),
    );
  }
}
