int readPercent(double fraction) =>
    (fraction * 100 + 1e-9).floor().clamp(0, 100);
