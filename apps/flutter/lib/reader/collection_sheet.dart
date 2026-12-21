import 'package:material_ui/material_ui.dart';

import '../kit.dart';
import '../ui/reader_sheet.dart';

import 'components.dart';

Future<void> showCollectionSheet(
  BuildContext context,
  Widget page,
  ReaderLocation location,
) => showReaderSheet<void>(
  context: context,
  routeSettings: RouteSettings(arguments: location),
  constraints: const BoxConstraints(maxWidth: 780),
  backgroundColor: Tones.of(context).canvas,
  barrierColor: const Color(0x99000000),
  rounded: true,
  builder: (context) => LayoutBuilder(
    builder: (context, bounds) => SizedBox(
      height:
          bounds.maxHeight -
          (bounds.maxHeight >= 540
              ? displayOf(context).sidePanels
                    ? (bounds.maxHeight * .105).clamp(64.0, 102.0)
                    : 64.0
              : 0.0),
      child: Stack(
        fit: StackFit.expand,
        children: [
          page,
          Align(
            alignment: Alignment.topCenter,
            child: IgnorePointer(
              child: Container(
                margin: const EdgeInsets.only(top: 6),
                width: 36,
                height: 4,
                decoration: pane(
                  fill: Tones.of(context).ink.withValues(alpha: .28),
                ),
              ),
            ),
          ),
        ],
      ),
    ),
  ),
);
