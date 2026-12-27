import 'package:material_ui/material_ui.dart';

import '../../domain/arrival.dart';
import '../../kit.dart';
import '../front/parts.dart';
import '../i18n/language.dart';
import 'pieces.dart';

class NothingFound extends StatelessWidget {
  const NothingFound(
    this.lookup, {
    required this.look,
    this.again,
    this.more,
    this.offer,
    super.key,
  });
  final BookLookup lookup;
  final VoidCallback look;
  final VoidCallback? again, more;
  final Widget? offer;

  @override
  Widget build(BuildContext context) {
    final words = context.words;
    final silent = lookup.silent.join(', ');
    return Container(
      width: double.infinity,
      margin: const EdgeInsets.symmetric(horizontal: UiEdge.page),
      padding: const EdgeInsets.all(18),
      decoration: BoxDecoration(
        color: tabFill(Tones.of(context)),
        borderRadius: BorderRadius.circular(UiCorner.lifted),
      ),
      child: Column(
        crossAxisAlignment: CrossAxisAlignment.start,
        children: [
          Semantics(
            header: true,
            container: true,
            child: text(
              lookup.unreached
                  ? words.addingLookupUnreached
                  : words.addingNothingFound,
              PhoneText.body.size,
              weight: FontWeight.w700,
              tracking: -.35,
            ),
          ),
          gap(4),
          text(
            [
              if (lookup.unreached)
                words.addingLookupUnreachedNote(silent)
              else ...[
                words.addingNothingFoundNote,
                if (silent.isNotEmpty) words.addingFindRecordSilent(silent),
              ],
            ].join(' '),
            PhoneText.second.size,
            color: quietOnTint(context),
            tracking: -.2,
            height: 1.32,
          ),
          gap(16),
          Semantics(
            explicitChildNodes: true,
            child: PillRow([
              if (again case final retry? when lookup.silent.isNotEmpty)
                Pill(words.addingTryAgain, retry),
              Pill(words.addingLookYourself, look),
              if (more case final open? when !lookup.unreached)
                Pill(words.addingAnotherPlace, open),
            ]),
          ),
          ?offer,
        ],
      ),
    );
  }
}
