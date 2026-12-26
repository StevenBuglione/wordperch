import 'package:material_ui/material_ui.dart';

import '../../kit.dart';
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
    final side = WideRoom.side(MediaQuery.sizeOf(context).width);
    return Padding(
      padding: EdgeInsets.fromLTRB(side, 6, side, 3),
      child: BarRow(
        height: TopRow.height(context),
        title: const SizedBox.shrink(),
        large: RidingTitle(
          Align(
            alignment: AlignmentDirectional.centerStart,
            child: Semantics(
              header: true,
              child: PhoneTitle(title, landscape: false),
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
    final side = WideRoom.side(MediaQuery.sizeOf(context).width) - UiEdge.page;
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

  static const least = 330.0, alone = 680.0, under = 44.0;

  @override
  Widget build(BuildContext context) => WideRow(
    LayoutBuilder(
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
                child: Measured(child),
              ),
          ],
        );
      },
    ),
  );
}
