>>> from hifitime import *
>>> epoch = Epoch("2000-02-29T14:57:29.000000037 UTC")
>>> print(epoch)
2000-02-29T14:57:29.000000037 UTC
>>> print(epoch.timedelta(epoch_tai))
32 s
