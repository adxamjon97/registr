# Makes the certificates of these tests anew: cd tests/net && bash make.sh. The keys open nothing but servers inside tests.
set -e
T=$(mktemp -d); O=$PWD
D="-days 36500 -sha256"
ca(){ openssl req -x509 -newkey ec -pkeyopt ec_paramgen_curve:P-256 -nodes -keyout $T/$1.key -out $T/$1.pem $D -subj "/CN=Registr test $1" -addext "basicConstraints=critical,CA:TRUE" -addext "keyUsage=critical,keyCertSign,cRLSign" 2>/dev/null; }
cert(){ # name ca san usage extra
 openssl req -newkey ec -pkeyopt ec_paramgen_curve:P-256 -nodes -keyout $T/$1.key -out $T/$1.csr -subj "/CN=$1" 2>/dev/null
 printf "subjectAltName=$3\nextendedKeyUsage=$4\nbasicConstraints=critical,CA:FALSE\n" > $T/$1.ext
 if [ -n "$5" ]; then touch $T/index; echo 04 > $T/serial; printf "[ca]\ndefault_ca=d\n[d]\ndatabase=$T/index\nserial=$T/serial\nnew_certs_dir=$T\ndefault_md=sha256\npolicy=p\n[p]\ncommonName=supplied\n" > $T/c; openssl ca -batch -config $T/c -cert $T/$2.pem -keyfile $T/$2.key -in $T/$1.csr -out $T/$1.x -extfile $T/$1.ext -startdate 20200101000000Z -enddate 20210101000000Z; openssl x509 -in $T/$1.x -out $T/$1.pem; else openssl x509 -req -in $T/$1.csr -CA $T/$2.pem -CAkey $T/$2.key -set_serial $6 -out $T/$1.pem -extfile $T/$1.ext $D; fi
 cat $T/$1.pem $T/$1.key > $O/$1.pem; }
ca ca; ca stranger; cp $T/ca.pem $O/ca.pem
cert server ca "DNS:localhost,IP:127.0.0.1" serverAuth "" 2
cert other ca "DNS:other.example.ru" serverAuth "" 3
cert expired ca "DNS:localhost,IP:127.0.0.1" serverAuth old 4
cert unknown stranger "DNS:localhost,IP:127.0.0.1" serverAuth "" 5
cert client ca "DNS:client.example.ru" clientAuth "" 6
rm -r $T; ls -l $O
# keys of tokens, as openssl writes them in both of its ways
K=$O/keys; mkdir -p $K
openssl genpkey -algorithm RSA -pkeyopt rsa_keygen_bits:2048 -out $K/rsa.pem 2>/dev/null; openssl rsa -in $K/rsa.pem -traditional -out $K/rsa1.pem 2>/dev/null; openssl pkey -in $K/rsa.pem -pubout -out $K/rsa.pub; openssl rsa -in $K/rsa.pem -RSAPublicKey_out -out $K/rsa1.pub 2>/dev/null
openssl ecparam -name prime256v1 -genkey -out $K/ec1.pem; openssl pkcs8 -topk8 -nocrypt -in $K/ec1.pem -out $K/ec.pem; openssl pkey -in $K/ec.pem -pubout -out $K/ec.pub
openssl genpkey -algorithm ed25519 -out $K/ed.pem; openssl pkey -in $K/ed.pem -pubout -out $K/ed.pub
