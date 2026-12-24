import 'package:material_ui/material_ui.dart';

import '../../ui/tones.dart';
import 'facts.dart';
import 'family.dart';
import 'home_page.dart';
import 'home_settings.dart';
import 'letter.dart';

class ServerVisit extends StatefulWidget {
  const ServerVisit(this.facts, {this.settings = true, super.key});
  final HomeFacts facts;
  final bool settings;

  @override
  State<ServerVisit> createState() => _ServerVisitState();
}

class _ServerVisitState extends State<ServerVisit> {
  Rect? _letter;

  void _open(Rect from) => setState(() => _letter = from);
  void _close() => setState(() => _letter = null);

  @override
  Widget build(BuildContext context) {
    final facts = widget.facts, open = _letter != null;
    return Stack(
      children: [
        if (widget.settings)
          ServerHomeC(facts, arrives: true, letterOpen: open, openLetter: _open)
        else
          ServerHomeA(
            facts,
            arrives: true,
            letterOpen: open,
            openLetter: _open,
          ),
        if (_letter case final from?)
          Positioned.fill(
            child: widget.settings
                ? LetterOpening(
                    from,
                    paper: Tones.of(context).canvas,
                    page: UpdatesPage(facts, back: _close),
                  )
                : LetterOpening(from, page: LetterPage(facts, close: _close)),
          ),
      ],
    );
  }
}
