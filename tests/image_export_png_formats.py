#!/usr/bin/env python3
"""Packed grayscale and indexed PNG export with exact bytes and strict rejection."""
import hashlib
import struct
import unittest
import zlib
import cos_image_export as ie

def png(color, depth, width, rows, chunks=(), compressed=None):
    raw=b"".join(rows)
    return (b"\x89PNG\r\n\x1a\n"+ie.chunk(b"IHDR",struct.pack(">IIBBBBB",width,len(rows),depth,color,0,0,0))
            +b"".join(ie.chunk(k,v) for k,v in chunks)
            +ie.chunk(b"IDAT",zlib.compress(raw) if compressed is None else compressed)+ie.chunk(b"IEND",b""))

class Formats(unittest.TestCase):
    def setUp(self):
        self.f=f=ie.ImageExport()
        self.addCleanup(f.doCleanups)
        f.setUp()

    def test_grayscale_and_alpha(self):
        for depth,row in [(1,b"\0\xa0"),(2,b"\0\x18"),(4,b"\0\x13\x50"),(8,b"\0\x10\x30\x50"),(16,b"\0\x10\x00\x30\x00\x50\x00")]:
            data=png(0,depth,3,[row])
            path=f"gray-{depth}.png"
            reply=self.f.p.signed(ie.TOOL,ie.args(path,data,expected_sha256=hashlib.sha256(data).hexdigest()))
            self.assertEqual((reply["width"],reply["height"]),(3,1))
            self.assertEqual((self.f.root/path).read_bytes(),data)
        for depth,row in [(8,b"\0\x20\xff\x40\x00"),(16,b"\0\x20\x00\xff\xff\x40\x00\x00\x00")]:
            data=png(4,depth,2,[row])
            path=f"alpha-{depth}.png"
            self.f.p.signed(ie.TOOL,ie.args(path,data))
            self.assertEqual((self.f.root/path).read_bytes(),data)

    def test_indexed_packed_partial_palette_and_transparency(self):
        for depth,row in [(1,b"\0\x40"),(2,b"\0\x18"),(4,b"\0\x01\x20"),(8,b"\0\x00\x01\x02")]:
            palette=b"\xff\0\0\0\xff\0" if depth==1 else b"\xff\0\0\0\xff\0\0\0\xff"
            # A filtered second row, reconstructed from the first via Up.
            data=png(3,depth,3,[row,b"\x02"+b"\0"*(len(row)-1)],[(b"PLTE",palette),(b"tRNS",b"\0\xff")])
            path=f"indexed-{depth}.png"
            self.f.p.signed(ie.TOOL,ie.args(path,data))
            self.assertEqual((self.f.root/path).read_bytes(),data)

    def test_all_filters_and_truecolor_16(self):
        palette=b"\xff\0\0\0\xff\0\0\0\xff"
        # All five filters represent the same three indices [0,1,2].
        rows=[b"\0\0\x01\x02",b"\x01\0\x01\x01",b"\x02\0\0\0",
              b"\x03\0\x01\x01",b"\x04\0\0\0"]
        data=png(3,8,3,rows,[(b"PLTE",palette)])
        self.f.p.signed(ie.TOOL,ie.args("filters.png",data))
        self.assertEqual((self.f.root/"filters.png").read_bytes(),data)
        for color,row in [(2,b"\0\x12\x34\x56\x78\x9a\xbc"),(6,b"\0\x12\x34\x56\x78\x9a\xbc\xff\xff")]:
            data=png(color,16,1,[row])
            path=f"color-{color}.png"
            self.f.p.signed(ie.TOOL,ie.args(path,data))
            self.assertEqual((self.f.root/path).read_bytes(),data)

    def test_invalid_palette_or_index_never_published(self):
        palette=b"\xff\0\0\0\xff\0"
        bad=[
            png(3,2,1,[b"\0\0"]),
            png(3,1,1,[b"\0\0"],[(b"PLTE",palette+b"\0\0\0")]),
            png(3,2,1,[b"\0\x80"],[(b"PLTE",palette)]),
            png(3,8,2,[b"\x01\x01\x01"],[(b"PLTE",palette)]),
            png(3,8,1,[b"\0\x01",b"\x02\x01"],[(b"PLTE",palette)]),
            png(3,2,1,[b"\0\0"],[(b"tRNS",b"\0"),(b"PLTE",palette)]),
            png(3,2,1,[b"\0\0"],[(b"PLTE",palette),(b"tRNS",b"\0\0\0")]),
            png(0,8,1,[b"\0\0"],[(b"PLTE",palette)]),
            png(4,8,1,[b"\0\0\0"],[(b"tRNS",b"\0\0")]),
            png(3,2,1,[b"\0\0"],[(b"PLTE",palette)],zlib.compress(b"\0\0")[:-1]),
        ]
        for data in bad:
            with self.subTest(data=data.hex()):
                self.f.reject(ie.args("bad.png",data))
                self.assertFalse((self.f.root/"bad.png").exists())
        self.assertEqual(self.f.p.signed(ie.pt.TOOL,{"action":"list"})["checkpoints"],[])

if __name__=="__main__":
    unittest.main(verbosity=2)
