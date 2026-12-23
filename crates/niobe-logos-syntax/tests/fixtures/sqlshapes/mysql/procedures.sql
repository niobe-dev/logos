-- SPDX-License-Identifier: Apache-2.0
-- Copyright (c) Viacheslav Shynkarenko

CREATE TABLE `orders` (
  `id` int unsigned NOT NULL AUTO_INCREMENT,
  `total` decimal(10,2) NOT NULL DEFAULT '0.00',
  `note` varchar(200) DEFAULT 'it\'s new',
  PRIMARY KEY (`id`),
  KEY `orders_by_total` (`total`)
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4;

DELIMITER //

-- Adds a line to an order and keeps its total.
CREATE DEFINER=`app`@`localhost` PROCEDURE `add_line`(IN order_id INT, IN amount DECIMAL(10,2))
BEGIN
  UPDATE `orders` SET `total` = `total` + amount WHERE `id` = order_id;
  IF amount > 100 THEN
    UPDATE `orders` SET `note` = 'large' WHERE `id` = order_id;
  END IF;
END //

CREATE TRIGGER `orders_checked` BEFORE INSERT ON `orders`
FOR EACH ROW
BEGIN
  IF NEW.total < 0 THEN
    SET NEW.total = 0;
  END IF;
END //

DELIMITER ;

CREATE INDEX orders_by_note ON orders (note);
