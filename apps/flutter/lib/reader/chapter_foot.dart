import 'package:flutter/widgets.dart';

import 'page_taps.dart';

class ChapterFoot extends StatelessWidget {
  const ChapterFoot({
    required this.height,
    required this.text,
    required this.foot,
    super.key,
  });
  final double height;
  final Widget text, foot;

  @override
  Widget build(BuildContext context) => SizedBox(
    height: height,
    child: ClipRect(
      child: CustomMultiChildLayout(
        delegate: _Under(),
        children: [
          LayoutId(id: _Part.text, child: text),
          LayoutId(id: _Part.foot, child: OwnTap(foot)),
        ],
      ),
    ),
  );
}

enum _Part { text, foot }

class _Under extends MultiChildLayoutDelegate {
  @override
  void performLayout(Size size) {
    final text = layoutChild(_Part.text, BoxConstraints.loose(size));
    positionChild(_Part.text, Offset.zero);
    final foot = layoutChild(
      _Part.foot,
      BoxConstraints(minWidth: size.width, maxWidth: size.width),
    );
    final fits = text.height + foot.height <= size.height;
    positionChild(_Part.foot, Offset(0, fits ? text.height : size.height * 2));
  }

  @override
  bool shouldRelayout(_Under old) => false;
}
