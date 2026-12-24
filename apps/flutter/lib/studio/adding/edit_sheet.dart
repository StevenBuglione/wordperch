import 'package:material_ui/material_ui.dart';

import '../../kit.dart';
import '../front/pieces.dart';
import 'arrival_card.dart';
import 'details_page.dart';
import 'facts.dart';

Future<void> editFact(BuildContext context, BookFact fact) =>
    smallSheet(context, EditBody(fact));

class EditBody extends StatefulWidget {
  const EditBody(this.fact, {super.key});
  final BookFact fact;

  @override
  State<EditBody> createState() => _EditBodyState();
}

class _EditBodyState extends State<EditBody> {
  late final words = TextEditingController(text: widget.fact.value);

  @override
  void dispose() {
    words.dispose();
    super.dispose();
  }

  void _take(String value) => setState(() => words.text = value);

  @override
  Widget build(BuildContext context) {
    final tones = Tones.of(context);
    final fact = widget.fact;
    return Column(
      crossAxisAlignment: CrossAxisAlignment.start,
      children: [
        Row(
          children: [
            Expanded(
              child: text(
                fact.label,
                22,
                weight: FontWeight.w700,
                tracking: -.55,
              ),
            ),
            Pill('Save', () => Navigator.pop(context), strong: true),
          ],
        ),
        gap(16),
        TextField(
          controller: words,
          minLines: 1,
          maxLines: 6,
          cursorColor: GlassSurface.selection(context),
          style: type(17, color: tones.ink, tracking: -.35, optical: true),
          decoration: InputDecoration(
            filled: true,
            fillColor: tabFill(tones),
            contentPadding: const EdgeInsets.symmetric(
              horizontal: 16,
              vertical: 15,
            ),
            border: OutlineInputBorder(
              borderRadius: BorderRadius.circular(16),
              borderSide: BorderSide.none,
            ),
          ),
        ),
        if (fact.others.isNotEmpty) ...[
          gap(22),
          text('Also found', 13, color: quiet(context)),
          gap(4),
          for (final other in fact.others)
            Press(
              '${other.value}, ${other.from}',
              () => _take(other.value),
              Padding(
                padding: const EdgeInsets.symmetric(vertical: 9),
                child: SizedBox(
                  width: double.infinity,
                  child: Column(
                    crossAxisAlignment: CrossAxisAlignment.start,
                    children: [
                      text(other.value, 17, tracking: -.35),
                      text(other.from, 13, color: quiet(context)),
                    ],
                  ),
                ),
              ),
              radius: 10,
              grow: false,
            ),
        ],
        gap(12),
        text(
          'What you type stays, even when the book is looked up again.',
          13,
          color: quiet(context),
        ),
      ],
    );
  }
}
