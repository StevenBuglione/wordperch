import 'package:material_ui/material_ui.dart';

import 'facts.dart';
import 'home_page.dart';
import 'letter.dart';

class ServerVisit extends StatefulWidget {
  const ServerVisit(this.facts, {super.key});
  final HomeFacts facts;

  @override
  State<ServerVisit> createState() => _ServerVisitState();
}

class _ServerVisitState extends State<ServerVisit> {
  Rect? _letter;

  @override
  Widget build(BuildContext context) => Stack(
    children: [
      ServerHomeA(
        widget.facts,
        arrives: true,
        letterOpen: _letter != null,
        openLetter: (from) => setState(() => _letter = from),
      ),
      if (_letter case final from?)
        Positioned.fill(
          child: LetterOpening(
            from,
            widget.facts,
            close: () => setState(() => _letter = null),
          ),
        ),
    ],
  );
}
