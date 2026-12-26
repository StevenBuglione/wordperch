import 'dart:math' as math;

import 'package:material_ui/material_ui.dart';

import '../../kit.dart';
import '../../ui/adaptive.dart';
import '../../ui/riding_title.dart';
import '../../ui/top_row.dart';
import '../phone_chrome.dart';
import 'room.dart';

class WideTitle extends StatelessWidget {
  const WideTitle(this.title, {this.tools = const [], super.key});
  final String title;
  final List<Widget> tools;

  @override
  Widget build(BuildContext context) {
    final side = WideRoom.sideOf(context);
    final short = displayOf(context).short;
    return Padding(
      padding: EdgeInsets.fromLTRB(side, 6, side, 3),
      child: BarRow(
        height: TopRow.height(context, landscape: short),
        title: const SizedBox.shrink(),
        large: RidingTitle(
          Align(
            alignment: AlignmentDirectional.centerStart,
            child: Semantics(
              header: true,
              child: PhoneTitle(title, landscape: short),
            ),
          ),
        ),
        trailing: Row(
          mainAxisSize: MainAxisSize.min,
          spacing: 10,
          children: [...tools, ?PhoneChrome.accountOf(context)],
        ),
      ),
    );
  }
}

class Measured extends StatelessWidget {
  const Measured(this.child, {super.key});
  final Widget child;

  @override
  Widget build(BuildContext context) => LayoutBuilder(
    builder: (context, box) {
      final around = MediaQuery.of(context);
      return MediaQuery(
        data: around.copyWith(size: Size(box.maxWidth, around.size.height)),
        child: child,
      );
    },
  );
}

class WideRow extends StatelessWidget {
  const WideRow(this.child, {this.bleeds = false, super.key});
  final Widget child;
  final bool bleeds;

  @override
  Widget build(BuildContext context) {
    final side = displayOf(context).abreast
        ? WideRoom.sideOf(context) - UiEdge.page
        : 0.0;
    return Padding(
      padding: EdgeInsetsDirectional.only(start: side, end: bleeds ? 0 : side),
      child: Measured(child),
    );
  }
}

class SideBySide extends StatelessWidget {
  const SideBySide(
    this.children, {
    this.shares = const [],
    this.gap = 16,
    super.key,
  });
  final List<Widget> children;
  final List<int> shares;
  final double gap;

  @override
  Widget build(BuildContext context) =>
      WideRow(Abreast(children, shares: shares, gap: gap));
}

class Abreast extends StatelessWidget {
  const Abreast(
    this.children, {
    this.shares = const [],
    this.gap = 16,
    super.key,
  });
  final List<Widget> children;
  final List<int> shares;
  final double gap;

  static const least = 330.0, alone = 680.0, under = 44.0;

  @override
  Widget build(BuildContext context) => LayoutBuilder(
    builder: (context, box) {
      final scale = MediaQuery.textScalerOf(context).scale(17) / 17;
      final each =
          (box.maxWidth - gap * (children.length - 1)) / children.length;
      if (children.length == 1) {
        return Align(
          alignment: AlignmentDirectional.topStart,
          child: ConstrainedBox(
            constraints: BoxConstraints(maxWidth: alone * scale),
            child: Measured(children.single),
          ),
        );
      }
      if (each < least * scale) {
        return Column(
          crossAxisAlignment: CrossAxisAlignment.stretch,
          spacing: under,
          children: [for (final child in children) Measured(child)],
        );
      }
      return Row(
        crossAxisAlignment: CrossAxisAlignment.start,
        spacing: gap,
        children: [
          for (final (i, child) in children.indexed)
            Expanded(
              flex: i < shares.length ? shares[i] : 1,
              child: FocusTraversalGroup(child: Measured(child)),
            ),
        ],
      );
    },
  );
}

class WideTiles extends StatelessWidget {
  const WideTiles(
    this.tiles, {
    this.columns = 3,
    this.least = 380,
    this.most = 620,
    super.key,
  });
  final List<Widget> tiles;
  final int columns;
  final double least, most;

  static const gap = 14.0;

  @override
  Widget build(BuildContext context) => LayoutBuilder(
    builder: (context, box) {
      final scale = MediaQuery.textScalerOf(context).scale(17) / 17;
      final room = box.maxWidth - 2 * UiEdge.page;
      final across = ((room + gap) / (least * scale + gap)).floor().clamp(
        1,
        columns,
      );
      final each = math.min((room - gap * (across - 1)) / across, most * scale);
      final around = MediaQuery.of(context);
      return Padding(
        padding: const EdgeInsets.symmetric(horizontal: UiEdge.page),
        child: MediaQuery(
          data: around.copyWith(
            size: Size(each + 2 * UiEdge.page, around.size.height),
          ),
          child: Wrap(
            spacing: gap,
            runSpacing: gap,
            children: [
              for (final tile in tiles) SizedBox(width: each, child: tile),
            ],
          ),
        ),
      );
    },
  );
}

class FrontBeside extends StatelessWidget {
  const FrontBeside(this.picture, this.words, {super.key});
  final Widget? picture;
  final Widget words;

  @override
  Widget build(BuildContext context) {
    final width = MediaQuery.sizeOf(context).width;
    final side = WideRoom.sideOf(context);
    final shown = picture;
    return Padding(
      padding: EdgeInsetsDirectional.only(
        start: shown == null ? side - UiEdge.page : side,
        end: side - UiEdge.page,
      ),
      child: Row(
        spacing: width >= WideRoom.columns ? 32 : 20,
        children: [
          ?shown,
          Expanded(
            child: Align(
              alignment: AlignmentDirectional.centerStart,
              child: ConstrainedBox(
                constraints: const BoxConstraints(maxWidth: 700),
                child: Measured(words),
              ),
            ),
          ),
        ],
      ),
    );
  }
}
