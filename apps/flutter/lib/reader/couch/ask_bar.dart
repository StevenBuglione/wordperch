import 'dart:async';

import 'package:material_ui/material_ui.dart';

import '../../kit.dart';
import '../../speech/dictation.dart';
import '../i18n/language.dart';
import 'rows.dart';

class CouchAsk extends StatefulWidget {
  const CouchAsk(
    this.ask, {
    required this.ideas,
    this.answering,
    this.first,
    this.speech,
    super.key,
  });
  final ValueChanged<String> ask;
  final List<String> ideas;
  final VoidCallback? answering;
  final FocusNode? first;
  final Dictation? speech;

  @override
  State<CouchAsk> createState() => _CouchAskState();
}

class _CouchAskState extends State<CouchAsk> {
  late final _speech = widget.speech ?? Dictation();
  bool _hears = false, _listening = false, _missed = false, _phone = false;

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
    super.dispose();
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

  @override
  Widget build(BuildContext context) {
    final words = context.words;
    if (widget.answering case final stop?) {
      return Align(
        alignment: AlignmentDirectional.centerStart,
        child: action(
          words.settingsStop,
          Icons.stop_rounded,
          stop,
          tv: true,
          focusNode: widget.first,
        ),
      );
    }
    final line = _listening
        ? words.tvNoteListening
        : _missed
        ? words.couchNotHeard
        : _phone
        ? words.couchTypeHow
        : null;
    return Column(
      crossAxisAlignment: CrossAxisAlignment.stretch,
      children: [
        for (final (i, idea) in widget.ideas.indexed)
          CouchRow(
            idea,
            () => widget.ask(idea),
            icon: Icons.chat_bubble_outline_rounded,
            focusNode: i == 0 ? widget.first : null,
          ),
        gap(18),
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
              words.couchTypeOnPhone,
              Icons.smartphone,
              () => setState(() => _phone = !_phone),
              tv: true,
              focusNode: widget.ideas.isEmpty && !_hears ? widget.first : null,
            ),
          ],
        ),
        gap(18),
        Semantics(
          liveRegion: true,
          child: text(
            line ?? words.couchTalkOnPhone,
            CouchText.small,
            color: muted,
            height: 1.4,
          ),
        ),
      ],
    );
  }
}
