import 'package:material_ui/material_ui.dart';

import '../../kit.dart';
import '../i18n/language.dart';
import '../notes/writing.dart';
import 'deeds.dart';
import 'status.dart';

class DeedCard extends StatelessWidget {
  const DeedCard(this.deeds, {this.tallest = 420, super.key});
  final VoiceDeeds deeds;
  final double tallest;

  @override
  Widget build(BuildContext context) => ListenableBuilder(
    listenable: deeds,
    builder: (context, _) {
      final w = context.words, tones = Tones.of(context);
      final deed = deeds.latest;
      final line = deed?.said(w) ?? '';
      final buttons = [
        if (deed != null && deed.asks) ...[
          _Choice(deed.yes(w), () => deeds.answer(yes: true), filled: true),
          _Choice(deed.no(w), () => deeds.answer(yes: false)),
        ] else ...[
          if (deed != null && deed.undoable) _Choice(w.voiceUndo, deeds.undo),
          if (deed?.state == DeedState.unknown)
            _Choice(w.voiceCheck, deeds.checkAgain),
          if (deeds.chapterList case final open?)
            _Choice(w.readerContents, open),
          if (deeds.wayBack != null) _Choice(w.voiceBackHere, deeds.goBack),
        ],
      ];
      if (line.isEmpty && buttons.isEmpty) return const SizedBox.shrink();
      return Container(
        constraints: BoxConstraints(maxHeight: tallest),
        padding: const EdgeInsets.only(bottom: 14),
        child: DecoratedBox(
          decoration: pane(fill: tones.control, radius: 22),
          child: Padding(
            padding: const EdgeInsets.fromLTRB(16, 13, 16, 13),
            child: Column(
              mainAxisSize: MainAxisSize.min,
              crossAxisAlignment: CrossAxisAlignment.stretch,
              spacing: 10,
              children: [
                if (line.isNotEmpty)
                  Flexible(
                    child: SingleChildScrollView(
                      primary: false,
                      child: Column(
                        crossAxisAlignment: CrossAxisAlignment.stretch,
                        spacing: 10,
                        children: [
                          Semantics(
                            liveRegion: true,
                            child: text(
                              line,
                              16,
                              weight: FontWeight.w600,
                              phone: PhoneText.body,
                            ),
                          ),
                          if (deed != null && deed.asks) ...[
                            if (deed.words case final words?)
                              text(words, 17, height: 1.32),
                            if (deed.quote case final quote?)
                              WritingQuote('“$quote”', limit: 3),
                          ],
                        ],
                      ),
                    ),
                  ),
                if (buttons.isNotEmpty)
                  Wrap(spacing: 10, runSpacing: 8, children: buttons),
              ],
            ),
          ),
        ),
      );
    },
  );
}

class _Choice extends StatelessWidget {
  const _Choice(this.label, this.tap, {this.filled = false});
  final String label;
  final VoidCallback tap;
  final bool filled;

  @override
  Widget build(BuildContext context) {
    final tones = Tones.of(context);
    return FilledButton(
      style: FilledButton.styleFrom(
        minimumSize: const Size(44, 44),
        shape: const StadiumBorder(),
        backgroundColor: filled ? tones.ink : tones.ink.withValues(alpha: .12),
        foregroundColor: filled ? tones.canvas : tones.ink,
      ),
      onPressed: tap,
      child: Text(label, textAlign: TextAlign.center),
    );
  }
}
