import 'package:flutter/material.dart';

import '../kit.dart';
import 'components.dart';

Future<void> showCollectionSheet(
  BuildContext context,
  Widget page,
  ReaderLocation location,
) => showModalBottomSheet<void>(
  context: context,
  routeSettings: RouteSettings(arguments: location),
  isScrollControlled: true,
  useSafeArea: true,
  showDragHandle: false,
  constraints: const BoxConstraints(maxWidth: 780),
  backgroundColor: Tones.of(context).canvas,
  barrierColor: AccessScope.opaque(context)
      ? Tones.of(context).canvas.withValues(alpha: .94)
      : const Color(0x99000000),
  shape: const RoundedRectangleBorder(
    borderRadius: BorderRadius.vertical(top: Radius.circular(32)),
  ),
  clipBehavior: Clip.antiAlias,
  sheetAnimationStyle: AnimationStyle(
    duration: motion(context, 335),
    reverseDuration: motion(context, 255),
  ),
  builder: (context) => LayoutBuilder(
    builder: (context, bounds) => SizedBox(
      height:
          bounds.maxHeight -
          (bounds.maxHeight >= 540
              ? displayOf(context).landscapeTablet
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
