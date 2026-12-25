import 'dart:async';

import 'package:material_ui/material_ui.dart';

import '../../kit.dart';
import '../../speech/dictation.dart';
import '../../ui/couch/field.dart';
import '../i18n/language.dart';
import 'phone_input.dart';
import 'rows.dart';

class CouchAsk extends StatefulWidget {
  const CouchAsk(
    this.ask, {
    required this.ideas,
    this.answering,
    this.first,
    this.speech,
    this.phone = PhoneHelp.away,
    super.key,
  });
  final ValueChanged<String> ask;
  final List<String> ideas;
  final VoidCallback? answering;
  final FocusNode? first;
  final Dictation? speech;
  final PhoneHelp phone;

  @override
  State<CouchAsk> createState() => CouchAskState();
}

class CouchAskState extends State<CouchAsk> {
  late final _speech = widget.speech ?? Dictation();
  final _input = TextEditingController();
  final _field = FocusNode(debugLabel: 'Question');
  final _type = FocusNode(debugLabel: 'Type');
  bool _hears = false, _listening = false, _missed = false;
  bool _typing = false, _board = false;

  @override
  void initState() {
    super.initState();
    unawaited(_look());
  }

  Future<void> _look() async {
    final able = await _speech.available();
    if (mounted && able != _hears) setState(() => _hears = able);
  }

  @override
  void dispose() {
    if (_listening) _speech.cancel();
    _input.dispose();
    _field.dispose();
    _type.dispose();
    super.dispose();
  }

  FocusNode? get _button =>
      widget.ideas.isEmpty && !_hears ? widget.first ?? _type : _type;

  void _write({bool board = false}) {
    setState(() {
      _typing = true;
      _board = board;
    });
    WidgetsBinding.instance.addPostFrameCallback((_) {
      if (mounted) _field.requestFocus();
    });
  }

  bool back() {
    if (!_typing) return false;
    setState(() => _typing = _board = false);
    WidgetsBinding.instance.addPostFrameCallback((_) {
      if (mounted) _button?.requestFocus();
    });
    return true;
  }

  void _send(String words) {
    final said = words.trim();
    if (said.length < 2) return _field.requestFocus();
    _input.clear();
    setState(() => _typing = _board = false);
    widget.ask(said);
  }

  Future<void> _hear() async {
    if (_listening) return;
    setState(() {
      _listening = true;
      _missed = false;
    });
    final said = (await _speech.listen())?.trim() ?? '';
    if (!mounted) return;
    setState(() {
      _listening = false;
      _missed = said.length < 2;
    });
    if (said.length >= 2) widget.ask(said);
  }

  Widget _inset(Widget child) => Padding(
    padding: const EdgeInsets.symmetric(horizontal: CouchRow.inset),
    child: child,
  );

  @override
  Widget build(BuildContext context) {
    final words = context.words;
    if (widget.answering case final stop?) {
      return _inset(
        Align(
          alignment: AlignmentDirectional.centerStart,
          child: action(
            words.settingsStop,
            Icons.stop_rounded,
            stop,
            tv: true,
            focusNode: widget.first,
          ),
        ),
      );
    }
    final line = _listening
        ? words.tvNoteListening
        : _missed
        ? words.couchNotHeard
        : null;
    if (_typing) return _inset(_writing(words));
    final phone = widget.phone != PhoneHelp.away;
    return Column(
      crossAxisAlignment: CrossAxisAlignment.stretch,
      children: [
        if (phone) ...[_inset(PhoneLine(widget.phone)), gap(26)],
        for (final (i, idea) in widget.ideas.indexed)
          CouchRow(
            idea,
            () => widget.ask(idea),
            icon: Icons.chat_bubble_outline_rounded,
            focusNode: i == 0 ? widget.first : null,
          ),
        gap(18),
        _inset(
          Row(
            spacing: 20,
            children: [
              if (_hears)
                action(
                  words.couchAskAloud,
                  Icons.mic_none_rounded,
                  () => unawaited(_hear()),
                  tv: true,
                  focusNode: widget.ideas.isEmpty ? widget.first : null,
                ),
              action(
                phone ? words.couchTypeOnTv : words.couchTypeOnPhone,
                phone ? Icons.keyboard_outlined : Icons.smartphone,
                () => _write(board: phone),
                tv: true,
                focusNode: _button,
              ),
            ],
          ),
        ),
        if (line != null || !phone) ...[
          gap(18),
          _inset(
            Semantics(
              liveRegion: true,
              child: text(
                line ?? words.couchTalkOnPhone,
                CouchText.small,
                color: muted,
                height: 1.4,
              ),
            ),
          ),
        ],
      ],
    );
  }

  Widget _writing(ReaderStrings words) => Column(
    crossAxisAlignment: CrossAxisAlignment.stretch,
    children: [
      gap(84),
      CouchField(
        _input,
        _field,
        hint: words.couchTypeHere,
        icon: Icons.smartphone,
        keyboard: _board ? TextInputType.text : TextInputType.none,
        submit: _send,
        key: ValueKey(_board),
      ),
      gap(24),
      text(words.couchTypeHow, CouchText.small, color: muted, height: 1.4),
      if (!_board) ...[
        gap(20),
        Align(
          alignment: AlignmentDirectional.centerStart,
          child: action(
            words.couchTypeOnTv,
            Icons.keyboard_outlined,
            () => _write(board: true),
            tv: true,
          ),
        ),
      ],
    ],
  );
}
