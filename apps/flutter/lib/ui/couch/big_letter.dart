import 'package:flutter/foundation.dart';
import 'package:material_ui/material_ui.dart';

import '../motion.dart';
import '../typography.dart';
import 'glass.dart';

class CouchBigLetter extends StatefulWidget {
  const CouchBigLetter(this.letter, {super.key});
  final ValueListenable<String?> letter;

  static const side = 280.0;

  @override
  State<CouchBigLetter> createState() => _CouchBigLetterState();
}

class _CouchBigLetterState extends State<CouchBigLetter> {
  String _last = '';

  @override
  Widget build(BuildContext context) => IgnorePointer(
    child: Center(
      child: ValueListenableBuilder(
        valueListenable: widget.letter,
        builder: (context, letter, _) {
          if (letter != null) _last = letter;
          return AnimatedOpacity(
            opacity: letter == null ? 0 : 1,
            duration: motion(context, letter == null ? 220 : 90),
            child: _last.isEmpty
                ? const SizedBox.shrink()
                : Semantics(
                    liveRegion: letter != null,
                    label: _last,
                    excludeSemantics: true,
                    child: CouchGlass(
                      radius: 60,
                      child: SizedBox.square(
                        dimension: CouchBigLetter.side,
                        child: Center(
                          child: MediaQuery.withNoTextScaling(
                            child: text(
                              _last,
                              168,
                              weight: FontWeight.w700,
                              height: 1.1,
                            ),
                          ),
                        ),
                      ),
                    ),
                  ),
          );
        },
      ),
    ),
  );
}
