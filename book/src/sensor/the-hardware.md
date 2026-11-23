# What is known about the hardware

The [sensor case study](README.md) continued. `Volts` and `VoltPerKpa` are from [The units it needs](the-units-it-needs.md).

```graph
volts_per_count: 3.3 / 4096;

Calibration: { offset: Int, gain: Rational };
calibration: [{ offset: 12, gain: 1.0021 }, { offset: -7, gain: 0.9987 }];

sensor_zero: Volts & { amount: 0.2 };
sensitivity: VoltPerKpa & { amount: 0.03 };
```

The converter gives 4096 steps over 3.3 volts. Each channel was calibrated once, at the
factory: a number of counts to take off and a gain to correct by. The sensor gives 0.2 V at
zero pressure, and 0.03 V more for each kilopascal. All of this is known when the program
is compiled, and all of it is exact.
