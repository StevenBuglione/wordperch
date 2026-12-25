import 'dart:async';

import 'package:material_ui/material_ui.dart';

import '../../kit.dart';
import '../i18n/language.dart';

enum NextChoice { proceed, stay, review }

class FocusNext extends StatefulWidget {
  const FocusNext(this.chapter, {required this.review, super.key});
  final int chapter;
  final bool review;
  @override
  State<FocusNext> createState() => _FocusNextState();
}

class _FocusNextState extends State<FocusNext> with WidgetsBindingObserver {
  late final Timer timer;
  int left = 10;
  bool settled = false;
  double pull = 0;

  @override
  void initState() {
    super.initState();
    WidgetsBinding.instance.addObserver(this);
    timer = Timer.periodic(const Duration(seconds: 1), (_) {
      if (!mounted || settled) return;
      if (ModalRoute.of(context)?.isCurrent != true) {
        timer.cancel();
        return;
      }
      if (left == 1) {
        finish(NextChoice.proceed);
      } else {
        setState(() => left--);
      }
    });
  }

  void finish(NextChoice choice) {
    if (settled || ModalRoute.of(context)?.isCurrent != true) return;
    settled = true;
    timer.cancel();
    Navigator.pop(context, choice);
  }

  @override
  void didChangeAppLifecycleState(AppLifecycleState state) {
    if (state != AppLifecycleState.resumed) {
      timer.cancel();
      if (mounted) finish(NextChoice.stay);
    }
  }

  @override
  void dispose() {
    WidgetsBinding.instance.removeObserver(this);
    timer.cancel();
    super.dispose();
  }

  @override
  Widget build(BuildContext context) {
    final w = context.words;
    const gapSize = 18.0, ring = 56.0;
    return SafeArea(
      child: Center(
        child: SingleChildScrollView(
          padding: const EdgeInsets.all(16),
          child: ConstrainedBox(
            constraints: const BoxConstraints(maxWidth: 444),
            child: ToneScope(
              Tones.dark,
              child: GestureDetector(
                onVerticalDragStart: (_) => pull = 0,
                onVerticalDragUpdate: (e) => pull += e.delta.dy,
                onVerticalDragEnd: (_) {
                  if (pull > 48) finish(NextChoice.stay);
                },
                child: Material(
                  color: Tones.dark.raised,
                  borderRadius: BorderRadius.circular(30),
                  child: Padding(
                    padding: const EdgeInsets.all(22),
                    child: Column(
                      mainAxisSize: MainAxisSize.min,
                      crossAxisAlignment: CrossAxisAlignment.stretch,
                      children: [
                        Row(
                          children: [
                            SizedBox.square(
                              dimension: ring,
                              child: Stack(
                                alignment: Alignment.center,
                                children: [
                                  Positioned.fill(
                                    child: Padding(
                                      padding: const EdgeInsets.all(3),
                                      child: CircularProgressIndicator(
                                        strokeWidth: 3,
                                        strokeCap: StrokeCap.round,
                                        value: left / 10,
                                        color: gold,
                                        backgroundColor: glass,
                                      ),
                                    ),
                                  ),
                                  text('$left', 21, phone: PhoneText.lead),
                                ],
                              ),
                            ),
                            gap(16),
                            Expanded(
                              child: Column(
                                crossAxisAlignment: CrossAxisAlignment.start,
                                children: [
                                  text(
                                    w.readerPlaybackChapterComplete(
                                      widget.chapter,
                                    ),
                                    14,
                                    color: muted,
                                    lines: 1,
                                    phone: PhoneText.note,
                                  ),
                                  gap(6),
                                  text(
                                    w.readerChapterNext,
                                    30,
                                    label: true,
                                    lines: 1,
                                    phone: PhoneText.title,
                                  ),
                                ],
                              ),
                            ),
                          ],
                        ),
                        gap(gapSize),
                        Row(
                          children: [
                            Expanded(
                              child: action(
                                w.readerChapterContinue,
                                Icons.play_arrow_rounded,
                                () => finish(NextChoice.proceed),
                                primary: true,
                              ),
                            ),
                            gap(10),
                            Expanded(
                              child: action(
                                w.readerPlaybackPause,
                                null,
                                () => finish(NextChoice.stay),
                              ),
                            ),
                          ],
                        ),
                        if (widget.review) ...[
                          gap(gapSize),
                          action(
                            w.readerPlaybackLookBack(widget.chapter),
                            Icons.history,
                            () => finish(NextChoice.review),
                          ),
                        ],
                      ],
                    ),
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
