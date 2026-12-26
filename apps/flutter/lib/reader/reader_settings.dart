import 'package:material_ui/material_ui.dart';

import 'components.dart';
import 'i18n/language.dart';
import 'library_session.dart';
import 'settings/phone_settings.dart';
import 'shelves.dart';
import 'wide/settings.dart';

class ReaderSettings extends StatefulWidget {
  const ReaderSettings(
    this.session, {
    this.initial,
    this.start,
    required this.open,
    super.key,
  });
  final LibrarySession session;
  final String? initial;
  final SettingsStart? start;
  final BookAction open;
  @override
  State<ReaderSettings> createState() => _ReaderSettingsState();
}

class _ReaderSettingsState extends State<ReaderSettings> {
  LibrarySession get session => widget.session;
  bool _framed = false;

  @override
  Widget build(BuildContext context) {
    final display = displayOf(context);
    _framed =
        _framed ||
        display.roomy && ModalRoute.of(context) is! ModalBottomSheetRoute;
    if (_framed) return _beside(context);
    return PhoneSettings(session, open: widget.open, initial: widget.initial);
  }

  Widget _beside(BuildContext context) => WideSettings(
    start: widget.start,
    list: (chosen, choose) => PhoneSettings(
      session,
      open: widget.open,
      beside: (chosen: chosen, choose: choose),
    ),
    page: (row) => row.page(session, widget.open),
    place: (row) => row.location(context.words),
  );
}
