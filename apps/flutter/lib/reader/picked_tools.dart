import 'package:material_ui/material_ui.dart';

import '../kit.dart';
import 'i18n/language.dart';
import 'page_tone.dart';
import 'passage_tools.dart';

class PickedTools extends StatelessWidget {
  const PickedTools({
    required this.tools,
    required this.ink,
    required this.paper,
    required this.margins,
    required this.placed,
    required this.close,
    required this.note,
    this.lookUp,
    super.key,
  });
  final List<PassageAction> tools;
  final Color ink, paper;
  final EdgeInsets margins;
  final Alignment placed;
  final VoidCallback close, note;
  final VoidCallback? lookUp;

  @override
  Widget build(BuildContext context) => Padding(
    padding: margins,
    child: tools.isNotEmpty
        ? Align(alignment: placed, child: PassageTools(tools, ink, close))
        : Align(
            alignment: Alignment.bottomCenter,
            child: ToneScope(
              pageControlsTone(context, paper),
              child: Row(
                mainAxisSize: MainAxisSize.min,
                children: [
                  if (lookUp case final lookUp?)
                    circle(
                      context.words.clientLookUp,
                      Icons.menu_book_outlined,
                      lookUp,
                    ),
                  action(context.words.clientAddNote, Icons.edit_note, note),
                ],
              ),
            ),
          ),
  );
}
