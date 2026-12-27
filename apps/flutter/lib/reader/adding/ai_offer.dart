import 'package:material_ui/material_ui.dart';

import '../../kit.dart';
import '../front/parts.dart';
import '../i18n/language.dart';
import 'desk.dart';
import 'pieces.dart';

class AiOffer extends StatefulWidget {
  const AiOffer(this.desk, {this.books = 1, this.under = false, super.key});
  final AddingDesk desk;
  final int books;
  final bool under;

  @override
  State<AiOffer> createState() => _AiOfferState();
}

class _AiOfferState extends State<AiOffer> {
  bool busy = false;

  Future<void> _say({required bool on}) async {
    if (busy) return;
    setState(() => busy = true);
    await widget.desk.letAiLook(context, on: on);
    if (mounted) setState(() => busy = false);
  }

  @override
  Widget build(BuildContext context) {
    final words = context.words;
    final offer = Column(
      crossAxisAlignment: CrossAxisAlignment.start,
      children: [
        Semantics(
          header: true,
          container: true,
          child: text(
            widget.books == 1 ? words.addingAiAsk : words.addingAiAskMany,
            PhoneText.body.size,
            weight: FontWeight.w700,
            tracking: -.35,
          ),
        ),
        gap(4),
        ConstrainedBox(
          constraints: const BoxConstraints(maxWidth: 640),
          child: text(
            words.addingAiNote,
            PhoneText.second.size,
            color: quietOnTint(context),
            tracking: -.2,
            height: 1.32,
          ),
        ),
        gap(14),
        Semantics(
          explicitChildNodes: true,
          child: PillRow([
            Pill(words.addingAiYes, () => _say(on: true)),
            Pill(words.addingAiNo, () => _say(on: false)),
          ]),
        ),
      ],
    );
    return IgnorePointer(
      ignoring: busy,
      child: widget.under
          ? Container(
              width: double.infinity,
              margin: const EdgeInsets.only(top: 18),
              padding: const EdgeInsets.only(top: 16),
              decoration: BoxDecoration(border: Border(top: hairline(context))),
              child: offer,
            )
          : offer,
    );
  }
}

class AiOfferPanel extends StatelessWidget {
  const AiOfferPanel(this.desk, {required this.books, super.key});
  final AddingDesk desk;
  final int books;

  @override
  Widget build(BuildContext context) => Container(
    width: double.infinity,
    margin: const EdgeInsets.symmetric(horizontal: UiEdge.page),
    padding: const EdgeInsets.all(16),
    decoration: BoxDecoration(
      color: tabFill(Tones.of(context)),
      borderRadius: BorderRadius.circular(UiCorner.group),
    ),
    child: AiOffer(desk, books: books),
  );
}
