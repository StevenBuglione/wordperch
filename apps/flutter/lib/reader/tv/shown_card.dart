import 'dart:async';

import 'package:flutter/foundation.dart';
import 'package:flutter/services.dart';
import 'package:material_ui/material_ui.dart';

import '../../kit.dart';
import '../reading_session.dart';
import '../remote/card.dart';
import 'corner_card.dart';

class TvCards {
  TvCards(this.context, this.r, this.goOn);
  final BuildContext context;
  final ReadingSession r;
  final VoidCallback goOn;
  final _card = ValueNotifier<TvCard?>(null);

  Future<void> show(TvCard card) async {
    if (_card.value != null) {
      _card.value = card;
      return;
    }
    if (r.openOver.asking.value) return;
    _card.value = card;
    final read = r.focus && r.playing;
    if (read) r.pause();
    await showCornerCard<void>(context, r, ShownCard(r, _card));
    _card.value = null;
    if (read && !r.closed && !r.playing) goOn();
  }
}

class ShownCard extends StatefulWidget {
  const ShownCard(this.reader, this.card, {super.key});
  final ReadingSession reader;
  final ValueListenable<TvCard?> card;

  static const lasts = Duration(seconds: 14);

  @override
  State<ShownCard> createState() => _ShownCardState();
}

class _ShownCardState extends State<ShownCard> {
  Timer? _leave;
  late var _said = widget.card.value!;

  @override
  void initState() {
    super.initState();
    widget.reader.addListener(_goesOn);
    widget.card.addListener(_changes);
  }

  @override
  void didChangeDependencies() {
    super.didChangeDependencies();
    _wait();
  }

  void _goesOn() {
    if (widget.reader.focus && widget.reader.playing) _close();
  }

  void _changes() {
    final next = widget.card.value;
    if (next == null || !mounted) return;
    setState(() => _said = next);
    _wait();
  }

  void _wait() {
    _leave?.cancel();
    _leave = MediaQuery.accessibleNavigationOf(context)
        ? null
        : Timer(ShownCard.lasts, _close);
  }

  @override
  void dispose() {
    widget.reader.removeListener(_goesOn);
    widget.card.removeListener(_changes);
    _leave?.cancel();
    super.dispose();
  }

  void _close() {
    _leave?.cancel();
    if (mounted && (ModalRoute.of(context)?.isCurrent ?? false)) {
      Navigator.of(context).pop();
    }
  }

  KeyEventResult _key(FocusNode _, KeyEvent event) {
    if (event.logicalKey == LogicalKeyboardKey.goBack) {
      return KeyEventResult.ignored;
    }
    if (event is KeyDownEvent) _close();
    return KeyEventResult.handled;
  }

  @override
  Widget build(BuildContext context) {
    final card = _said, quiet = white.withValues(alpha: .7);
    return Focus(
      autofocus: true,
      onKeyEvent: _key,
      child: CornerCard(
        child: Semantics(
          liveRegion: true,
          child: Column(
            crossAxisAlignment: CrossAxisAlignment.start,
            mainAxisSize: MainAxisSize.min,
            children: [
              text(card.title, 40, book: true, weight: FontWeight.w600),
              if (card.note case final note?) ...[
                gap(4),
                text(note, 24, color: quiet, lines: 2),
              ],
              gap(16),
              text(card.body, 29, height: 1.38, lines: 9),
            ],
          ),
        ),
      ),
    );
  }
}
