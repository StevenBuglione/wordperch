import 'package:flutter/services.dart';
import 'package:material_ui/material_ui.dart';

import '../../domain/backup_storage.dart';
import '../i18n/language.dart';
import '../settings/phone_rows.dart';
import 'common.dart';
import 'copy_words.dart';

enum RecoveryKeyEnd { confirmed, lost }

Future<RecoveryKeyEnd?> showRecoveryKey(
  BuildContext context,
  String? shown,
  Future<void> Function(String end) confirm,
) => showPanel(context, RecoveryKeySheet(shown, confirm));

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
  String? _problem;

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
      _problem = null;
    });
    try {
      await widget.confirm(_end.text.trim());
      if (mounted) Navigator.pop(context, RecoveryKeyEnd.confirmed);
    } on Object catch (e) {
      if (mounted) setState(() => _problem = copyRefusal(context.words, e));
    } finally {
      if (mounted) setState(() => _busy = false);
    }
  }

  List<Widget> _key(ReaderStrings w, String key) => [
    PhoneGroup([RecoveryKeyText(key)], elevated: true),
    FilledButton(
      onPressed: () => setState(() => _saved = true),
      child: Text(w.copiesKeySaved),
    ),
    gap(8),
    TextButton(onPressed: _copy, child: Text(w.copiesKeyCopy)),
  ];

  List<Widget> _check(ReaderStrings w) => [
    PhoneGroup([
      Padding(
        padding: const EdgeInsets.symmetric(vertical: 10, horizontal: 20),
        child: TextField(
          controller: _end,
          enabled: !_busy,
          autofocus: true,
          autocorrect: false,
          enableSuggestions: false,
          textCapitalization: TextCapitalization.characters,
          textInputAction: TextInputAction.done,
          maxLength: _length,
          decoration: InputDecoration(
            labelText: w.copiesKeyEnd,
            counterText: '',
            border: InputBorder.none,
            filled: false,
            contentPadding: EdgeInsets.zero,
          ),
          onChanged: (_) => setState(() => _problem = null),
          onSubmitted: (_) => _confirm(),
        ),
      ),
    ], elevated: true),
    if (_problem case final problem?) ...[
      Semantics(
        liveRegion: true,
        child: text(
          problem,
          PhoneType.detail,
          color: destructiveTint(context),
          tracking: -.1,
          height: 1.3,
        ),
      ),
      gap(18),
    ],
    FilledButton(
      onPressed: _busy || _end.text.trim().length < _length ? null : _confirm,
      child: Text(w.copiesKeyConfirm),
    ),
    gap(8),
    TextButton(
      onPressed: _busy
          ? null
          : widget.shown == null
          ? () => Navigator.pop(context, RecoveryKeyEnd.lost)
          : () => setState(() => _saved = false),
      child: Text(widget.shown == null ? w.copiesKeyLost : w.copiesKeyAgain),
    ),
  ];

  @override
  Widget build(BuildContext context) {
    final w = context.words;
    return Column(
      crossAxisAlignment: CrossAxisAlignment.stretch,
      children: [
        Semantics(
          header: true,
          child: text(
            _saved ? w.copiesKeyCheck : w.copiesKeyTitle,
            23,
            bold: true,
          ),
        ),
        gap(10),
        text(
          _saved ? w.copiesKeyCheckNote : w.copiesKeyNote,
          PhoneType.row,
          color: muted,
          tracking: -.12,
          height: 1.35,
        ),
        gap(20),
        if (_saved) ..._check(w) else ..._key(w, widget.shown!),
      ],
    );
  }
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
