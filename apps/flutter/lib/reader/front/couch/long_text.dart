import 'dart:math' as math;

import 'package:flutter/services.dart';
import 'package:material_ui/material_ui.dart';

import '../../../kit.dart';
import '../../../ui/couch/bands.dart';
import '../../../ui/couch/bump.dart';
import '../../../ui/couch/follow.dart';
import '../../../ui/couch/press.dart';
import '../../components.dart';
import '../../i18n/language.dart';
import 'look.dart';

Future<void> showLongText(
  BuildContext context,
  String title,
  String told, {
  List<String> notes = const [],
}) => showPage<void>(context, LongText(title, told, notes: notes));

class LongText extends StatefulWidget {
  const LongText(this.title, this.told, {this.notes = const [], super.key});
  final String title, told;
  final List<String> notes;

  @override
  State<LongText> createState() => _LongTextState();
}

class _LongTextState extends State<LongText> {
  final _scroll = ScrollController();

  @override
  void dispose() {
    _scroll.dispose();
    super.dispose();
  }

  KeyEventResult _key(FocusNode _, KeyEvent event) {
    if (OkKey.keys.contains(event.logicalKey)) {
      if (event is KeyDownEvent) Navigator.maybePop(context);
      return KeyEventResult.handled;
    }
    if (!CouchKeys.moves(event) || !_scroll.hasClients) {
      return KeyEventResult.ignored;
    }
    final key = event.logicalKey;
    if (!CouchKeys.upright(key)) return KeyEventResult.handled;
    final position = _scroll.position;
    final goal = math.min(
      position.maxScrollExtent,
      math.max(
        0,
        position.pixels + (key == LogicalKeyboardKey.arrowDown ? 1 : -1) * 260,
      ),
    );
    if (goal == position.pixels) {
      CouchBump.ring(key);
    } else {
      Follow.to(context, position, goal.toDouble());
    }
    return KeyEventResult.handled;
  }

  @override
  Widget build(BuildContext context) {
    final words = context.words;
    final tones = Tones.of(context);
    return Scaffold(
      backgroundColor: tones.canvas,
      body: Focus(
        autofocus: true,
        onKeyEvent: _key,
        child: Semantics(
          focused: true,
          hint: words.commonClose,
          child: CouchBump(
            true,
            child: Center(
              child: SizedBox(
                width: 1180,
                child: SingleChildScrollView(
                  controller: _scroll,
                  physics: const ClampingScrollPhysics(),
                  padding: const EdgeInsets.symmetric(vertical: 110),
                  child: Column(
                    crossAxisAlignment: CrossAxisAlignment.start,
                    children: [
                      Semantics(
                        header: true,
                        child: text(
                          widget.title,
                          CouchSize.page,
                          weight: FontWeight.w700,
                          tracking: -1.5,
                          height: 1.1,
                        ),
                      ),
                      gap(34),
                      text(
                        widget.told,
                        CouchSize.name,
                        height: 1.5,
                        color: tones.coverCaption,
                      ),
                      for (final line in widget.notes) ...[
                        gap(22),
                        text(line, CouchSize.note, color: tones.secondary),
                      ],
                    ],
                  ),
                ),
              ),
            ),
          ),
        ),
      ),
    );
  }
}
