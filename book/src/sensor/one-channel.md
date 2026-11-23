# One channel

The [sensor case study](README.md) continued, with the names of the pages before.

```graph
channel: {
    cal:      Calibration,
    count:    Float64,
    volts:    Volts & { amount: (count - cal.offset) * (cal.gain * volts_per_count) },
    pressure: Pressure & ((volts - sensor_zero) / sensitivity),
};
```

`volts` is the count, calibrated and scaled. `pressure` subtracts the sensor's zero and
divides by its sensitivity. The division is the units library's `div`: it takes away the
powers, so volts divided by volts per kilopascal has the dims of a pressure, and
`Pressure &` checks that it does. A mistake in the units does not build: written
`volts / volt_per_kpa_wrong`, or with the volts added to a temperature, the dims do not
agree, the result is `never`, and reading it is an error ([Narrowing, combining and copying](../names/README.md)).
