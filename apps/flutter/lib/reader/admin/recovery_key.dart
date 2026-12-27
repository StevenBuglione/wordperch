import 'package:flutter/services.dart';
import 'package:material_ui/material_ui.dart';

import '../../domain/backup_storage.dart';
import '../../ui/leave_page.dart';
import '../../ui/whole_label.dart';
import '../i18n/language.dart';
import '../settings/phone_rows.dart';
import 'common.dart';
import 'copy_words.dart';
import 'fixed_sheet.dart';

enum RecoveryKeyEnd { confirmed, lost }

Future<RecoveryKeyEnd?> showRecoveryKey(
  BuildContext context,
  String? shown,
  Future<void> Function(String end) confirm,
) => showFixedSheet(context, RecoveryKeySheet(shown, confirm));

class RecoveryKeySheet extends StatefulWidget {
  const RecoveryKeySheet(this.shown, this.confirm, {super.key});
  final String? shown;
  final Future<void> Function(String end) confirm;

  @override
  State<RecoveryKeySheet> createState() => _RecoveryKeySheetState();
}

class _RecoveryKeySheetState extends State<RecoveryKeySheet> {
  static const _length = 4;

  final _end = TextEditingController();
  late bool _saved = widget.shown == null;
  bool _busy = false;
  Retold? _problemSaid;
  String? get _problem => _problemSaid?.call(shownWords);

  @override
  void dispose() {
    _end.dispose();
    super.dispose();
  }

  Future<void> _copy() async {
    try {
      await Clipboard.setData(ClipboardData(text: widget.shown!));
      if (mounted) toast(context, context.words.setupCopied);
    } on Object catch (_) {
      if (mounted) toast(context, context.words.clientCouldnTCopyTheCode);
    }
  }

  Future<void> _confirm() async {
    if (_busy || _end.text.trim().length < _length) return;
    setState(() {
      _busy = true;
      _problemSaid = null;
    });
    try {
      await holdPage(context, () => widget.confirm(_end.text.trim()));
      if (mounted) leavePage(context, RecoveryKeyEnd.confirmed);
    } on Object catch (e) {
      if (mounted) setState(() => _problemSaid = (w) => copyRefusal(w, e));
    } finally {
      if (mounted) setState(() => _busy = false);
    }
  }

  Widget _note(String note) => Padding(
    padding: const EdgeInsets.only(top: 10, bottom: 20),
    child: text(
      note,
      PhoneType.row,
      color: muted,
      tracking: -.12,
      height: 1.35,
    ),
  );

  Widget _field(ReaderStrings w) => PhoneGroup([
    Padding(
      padding: const EdgeInsets.symmetric(vertical: 10, horizontal: 20),
      child: TextField(
        controller: _end,
        enabled: !_busy,
        autofocus: true,
        autocorrect: false,
        enableSuggestions: false,
        textCapitalization: TextCapitalization.characters,
        textInputAction: TextInputAction.go,
        maxLength: _length,
        decoration: InputDecoration(
          labelText: WholeLabel.of(context, w.copiesKeyEnd).$1,
          label: WholeLabel.of(context, w.copiesKeyEnd).$2,
          counterText: '',
          border: InputBorder.none,
          filled: false,
          contentPadding: EdgeInsets.zero,
        ),
        onChanged: (_) => setState(() => _problemSaid = null),
        onSubmitted: (_) => _confirm(),
      ),
    ),
  ], elevated: true);

  Widget _show(ReaderStrings w, String key) => FixedSheet(
    w.copiesKeyTitle,
    [
      _note(w.copiesKeyNote),
      PhoneGroup([RecoveryKeyText(key)], elevated: true),
    ],
    main: (label: w.copiesKeySaved, run: () => setState(() => _saved = true)),
    second: (label: w.copiesKeyCopy, run: _copy),
  );

  Widget _check(ReaderStrings w) {
    final known = widget.shown != null;
    final typed = _end.text.trim().length >= _length;
    return FixedSheet(
      w.copiesKeyCheck,
      [
        _note(w.copiesKeyCheckNote),
        _field(w),
        if (_problem case final problem?) SheetProblem(problem),
      ],
      busy: _busy,
      main: (label: w.copiesKeyConfirm, run: typed ? _confirm : null),
      second: (
        label: known ? w.copiesKeyAgain : w.copiesKeyLost,
        run: _busy
            ? null
            : known
            ? () => setState(() => _saved = false)
            : () => Navigator.pop(context, RecoveryKeyEnd.lost),
      ),
    );
  }

  @override
  Widget build(BuildContext context) =>
      _saved ? _check(context.words) : _show(context.words, widget.shown!);
}

class RecoveryKeyText extends StatelessWidget {
  const RecoveryKeyText(this.recoveryKey, {super.key});
  final String recoveryKey;

  static const _size = 26.0, _roomForTwo = 40.0;

  @override
  Widget build(BuildContext context) {
    final large = MediaQuery.textScalerOf(context).scale(_size) > _roomForTwo;
    final lines = recoveryKeyLines(recoveryKey, beside: large ? 1 : 2);
    return Semantics(
      container: true,
      label: recoveryKey
          .split('-')
          .map((g) => g.split('').join(' '))
          .join(', '),
      excludeSemantics: true,
      child: Padding(
        padding: const EdgeInsets.fromLTRB(20, 18, 20, 18),
        child: Column(
          crossAxisAlignment: CrossAxisAlignment.stretch,
          children: [
            for (final (i, line) in lines.indexed) ...[
              if (i > 0) gap(10),
              text(
                line,
                _size,
                phone: PhoneText.heading,
                bold: true,
                tracking: 4,
                align: TextAlign.center,
              ),
            ],
          ],
        ),
      ),
    );
  }
}
